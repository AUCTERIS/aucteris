//! The app shell: sidebar, chat, bot panel — the three places everything lives.
//!
//! The shell owns the workspace, the composer draft and the run that is in
//! flight. Views are plain methods on it (sidebar.rs, chat.rs, composer.rs,
//! bot_panel.rs) so a click can mutate the one source of truth without an
//! event bus.

mod actions;
mod keys;
mod run;

use gpui::{
    App, Context, FocusHandle, Focusable, Pixels, Point, Render, ScrollHandle, SharedString, Task,
    Window, div, prelude::*, px,
};

use crate::application::engine;
use crate::domain::model::{self, AppearancePreference, Settings, Workspace};
use crate::infrastructure::storage::AppStorage;
use crate::presentation::theme::{Appearance, Theme, metrics, text as typo};
use crate::presentation::ui::dialog::{Dialog, ProviderPicker};
use aucteris_harness::protocol::{PermissionChoice, Scope};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

#[cfg(test)]
mod setup_question_reply_tests {
    use super::SetupQuestionReplyDraft;

    #[test]
    fn reply_draft_is_bound_to_one_card_and_cancel_clears_only_its_text() {
        let mut reply = SetupQuestionReplyDraft::default();
        reply.open(42, 2, 1);
        reply.set_text("A friendly tone".into());
        assert_eq!(reply.target(), Some((42, 2, 1)));
        assert_eq!(reply.text(), "A friendly tone");

        reply.cancel();
        assert_eq!(reply.target(), None);
        assert_eq!(reply.text(), "");
    }

    #[test]
    fn reply_draft_refuses_blank_or_wrong_target_submissions() {
        let mut reply = SetupQuestionReplyDraft::default();
        reply.open(42, 2, 1);
        assert!(!reply.can_submit(42, 2, 1));
        reply.set_text("   ".into());
        assert!(!reply.can_submit(42, 2, 1));
        reply.set_text("A friendly tone".into());
        assert!(!reply.can_submit(42, 3, 1));
        assert!(reply.can_submit(42, 2, 1));
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ContextTarget {
    Bot(u32),
    Team(u32),
}

fn show_right_panel(panel_open: bool, window_width: f32) -> bool {
    panel_open && window_width >= metrics::PANEL_COLLAPSE_WIDTH
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetupQuestionReplyDraft {
    target: Option<(u32, usize, usize)>,
    text: String,
}

impl SetupQuestionReplyDraft {
    pub(crate) fn open(&mut self, chat_id: u32, message: usize, part: usize) {
        self.target = Some((chat_id, message, part));
        self.text.clear();
    }

    pub(crate) fn target(&self) -> Option<(u32, usize, usize)> {
        self.target
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn set_text(&mut self, text: String) {
        self.text = text;
    }

    pub(crate) fn cancel(&mut self) {
        self.target = None;
        self.text.clear();
    }

    pub(crate) fn can_submit(&self, chat_id: u32, message: usize, part: usize) -> bool {
        self.target == Some((chat_id, message, part)) && !self.text.trim().is_empty()
    }
}

#[cfg(test)]
mod plugins_navigation_tests {
    use super::{Page, has_skills_escape_action, should_close_create_menu};

    #[test]
    fn plugins_pages_are_distinct_from_chat_and_open_on_skills_by_default() {
        assert!(Page::Skills.is_plugins_page());
        assert!(Page::Connectors.is_plugins_page());
        assert!(!Page::Chat.is_plugins_page());
        assert_eq!(Page::plugins_default(), Page::Skills);
        assert_ne!(Page::Skills, Page::Connectors);
        assert!(Page::Skills.captures_skills_typing(false));
        assert!(!Page::Skills.captures_skills_typing(true));
        assert!(!Page::Connectors.captures_skills_typing(false));
        assert!(!Page::Chat.captures_skills_typing(false));
        assert!(should_close_create_menu(true, "escape"));
        assert!(!should_close_create_menu(false, "escape"));
        assert!(!should_close_create_menu(true, "a"));
        assert!(!has_skills_escape_action(false, false, false));
        assert!(has_skills_escape_action(true, false, false));
        assert!(has_skills_escape_action(false, true, false));
        assert!(has_skills_escape_action(false, false, true));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Page {
    #[default]
    Chat,
    Skills,
    Connectors,
}

impl Page {
    pub(crate) fn plugins_default() -> Self {
        Self::Skills
    }

    pub(crate) fn is_plugins_page(self) -> bool {
        matches!(self, Self::Skills | Self::Connectors)
    }

    pub(crate) fn captures_skills_typing(self, sidebar_searching: bool) -> bool {
        self == Self::Skills && !sidebar_searching
    }
}

pub(crate) fn should_close_create_menu(create_menu_open: bool, key: &str) -> bool {
    create_menu_open && key == "escape"
}

pub(crate) fn has_skills_escape_action(
    has_pending_remove: bool,
    has_selected_skill: bool,
    has_query: bool,
) -> bool {
    has_pending_remove || has_selected_skill || has_query
}

pub struct Shell {
    pub(crate) workspace: Workspace,
    pub(crate) page: Page,
    pub(crate) skills_search: String,
    pub(crate) selected_skill: Option<String>,
    pub(crate) pending_skill_remove: Option<String>,
    pub(crate) skills_error: Option<String>,
    pub(crate) composio_catalog: Vec<aucteris_runtime_proto::ComposioToolkit>,
    pub(crate) composio_accounts: Vec<aucteris_runtime_proto::ComposioAccount>,
    pub(crate) composio_loading: bool,
    pub(crate) composio_loaded: bool,
    pub(crate) composio_show_all: bool,
    pub(crate) composio_error: Option<String>,
    pub(crate) composio_query: String,
    pub(crate) composio_key_input: String,
    pub(crate) composio_key_busy: bool,
    pub(crate) composio_status: aucteris_runtime_proto::ComposioStatus,
    pub(crate) composio_pending_disconnect: Option<String>,
    pub(crate) skills_installed_limit: usize,
    pub(crate) skills_external_limit: usize,
    pub(crate) skills_loaded: bool,
    pub(crate) skills_loading: bool,
    pub(crate) engine: Arc<engine::Engine>,
    storage: AppStorage,
    pub(crate) available_runtimes: Vec<engine::AgentCli>,
    pub(crate) appearance: Appearance,

    /// What the person is typing in the composer.
    pub(crate) draft: String,
    /// Preserved drafts for chats the person is not looking at. Keyed by chat
    /// id, in memory only: a draft is not a document worth syncing to disk.
    pub(crate) drafts: HashMap<u32, String>,
    /// What they are typing in the sidebar search.
    pub(crate) search: String,
    pub(crate) searching: bool,
    pub(crate) panel_open: bool,
    pub(crate) sidebar_collapsed: bool,

    pub(crate) focus: FocusHandle,
    pub(crate) skills_search_focus: FocusHandle,
    pub(crate) search_focus: FocusHandle,
    pub(crate) dialog_focus: FocusHandle,
    pub(crate) scroll: ScrollHandle,

    /// App-wide preferences. One bot's settings live in its own panel.
    pub(crate) settings: Settings,
    /// The open dialog, if any. Only one can be open at a time.
    pub(crate) dialog: Option<Dialog>,
    /// The bot panel's provider/model picker — same widget as the bot
    /// form's dropdown, with its own search/rail/scroll state.
    pub(crate) panel_picker: ProviderPicker,
    pub(crate) panel_picker_focus: FocusHandle,
    pub(crate) panel_picker_position: Option<Point<Pixels>>,
    pub(crate) permissions_open: bool,
    pub(crate) permissions_position: Option<Point<Pixels>>,
    /// Blink phase of the dialog form caret; any keystroke forces it on.
    pub(crate) caret_visible: bool,
    /// The sidebar's "+" menu: New bot / New team.
    pub(crate) create_menu_open: bool,
    pub(crate) context_menu: Option<(ContextTarget, Point<Pixels>)>,
    pub(crate) provider_expanded: HashSet<String>,
    /// Skills installed on this machine, scanned once at startup.
    pub(crate) skills: Vec<crate::infrastructure::skills::Skill>,
    /// Expanded long code blocks in the transcript, keyed by stable view id.
    pub(crate) expanded_code_blocks: HashSet<usize>,
    /// Files selected for the draft in each conversation.
    pub(crate) draft_attachments: HashMap<u32, Vec<String>>,

    /// The UI task consuming the in-flight run's events. Dropping it cancels
    /// the loop, so a stale run can never write into a newer one — no
    /// generation counter needed.
    pub(crate) run_task: Option<Task<()>>,
    pub(crate) run_bot: Option<u32>,
    /// Chat whose run is in flight. Runs are per chat, not global.
    pub(crate) run_chat: Option<u32>,
    /// Bot whose current run is the profile onboarding interview.
    pub(crate) setup_run_bot: Option<u32>,
    pub(crate) setup_approval_run: bool,
    pub(crate) setup_approval_active: bool,
    /// Setup question answer currently being composed inside its card.
    pub(crate) setup_question_reply_draft: SetupQuestionReplyDraft,
    /// Focus target for the card's inline answer field, kept apart from the
    /// composer so typing there never disturbs the ordinary draft.
    pub(crate) setup_question_reply_focus: FocusHandle,
    /// Setup question whose submission is being routed through the setup run.
    pub(crate) setup_question_reply: Option<(u32, usize, usize)>,
    /// The line the status strip shows while a run is live.
    pub(crate) status: Option<SharedString>,
    /// Question waiting for a typed answer from the composer.
    pub(crate) free_text_question: Option<(u64, usize)>,
    focus_pending: bool,
}

impl Shell {
    pub fn new(
        appearance: Appearance,
        engine: Arc<engine::Engine>,
        cx: &mut Context<Self>,
    ) -> Self {
        let storage = AppStorage::new(engine.data_dir());
        let (mut workspace, settings) = storage.load();
        let active_setup_bots: Vec<u32> = workspace
            .bots
            .iter()
            .filter(|bot| bot.setup_status == model::BotSetupStatus::InterviewInProgress)
            .map(|bot| bot.id)
            .collect();
        for chat in &mut workspace.chats {
            let setup_bot = chat
                .bot
                .is_some_and(|bot_id| active_setup_bots.contains(&bot_id));
            if !setup_bot {
                continue;
            }
            for message in &mut chat.messages {
                if message.author == model::Author::Bot
                    && !message.streaming
                    && message.parts.iter().any(|part| {
                        matches!(part, model::Part::Text(text) if text.contains("```aucteris-setup-question"))
                    })
                {
                    run::convert_setup_question_message(message);
                }
            }
        }
        let appearance = match settings.appearance {
            Some(AppearancePreference::Dark) => Appearance::Dark,
            Some(AppearancePreference::Light) => Appearance::Light,
            None => appearance,
        };
        let current_theme = Theme::of(cx);
        let font_sans = current_theme.font_sans.clone();
        let font_mono = current_theme.font_mono.clone();
        let mut theme = Theme::for_appearance(appearance);
        theme.font_sans = font_sans;
        theme.font_mono = font_mono;
        cx.set_global(theme);
        let available_runtimes = engine.available_runtimes().to_vec();
        // Ask each installed CLI which models it accepts, off the UI thread.
        // Until they answer, the picker shows the built-in catalog.
        let engine_for_models = Arc::clone(&engine);
        cx.spawn(async move |this, cx| {
            let discovered = cx
                .background_executor()
                .spawn(async move { engine_for_models.discover_models() })
                .await;
            if discovered > 0 {
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
        // Caret blink: dialog fields and the composer share one phase, so
        // the loop runs for the shell's lifetime — two notifications a
        // second is cheaper than tracking which surface holds the caret.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(530))
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.caret_visible = !shell.caret_visible;
                    cx.notify();
                });
            }
        })
        .detach();
        let mut shell = Self {
            workspace,
            page: Page::Chat,
            skills_search: String::new(),
            selected_skill: None,
            pending_skill_remove: None,
            skills_error: None,
            composio_catalog: Vec::new(),
            composio_accounts: Vec::new(),
            composio_loading: false,
            composio_loaded: false,
            composio_show_all: false,
            composio_error: None,
            composio_query: String::new(),
            composio_key_input: String::new(),
            composio_key_busy: false,
            composio_status: aucteris_runtime_proto::ComposioStatus::default(),
            composio_pending_disconnect: None,
            skills_installed_limit: 12,
            skills_external_limit: 12,
            skills_loaded: false,
            skills_loading: false,
            engine,
            storage,
            available_runtimes,
            appearance,
            draft: String::new(),
            drafts: HashMap::new(),
            search: String::new(),
            searching: false,
            panel_open: false,
            sidebar_collapsed: false,
            focus: cx.focus_handle(),
            skills_search_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            dialog_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            settings,
            dialog: None,
            panel_picker: ProviderPicker::default(),
            panel_picker_focus: cx.focus_handle(),
            panel_picker_position: None,
            permissions_open: false,
            permissions_position: None,
            caret_visible: true,
            create_menu_open: false,
            context_menu: None,
            provider_expanded: HashSet::new(),
            skills: Vec::new(),
            expanded_code_blocks: HashSet::new(),
            draft_attachments: HashMap::new(),
            run_task: None,
            run_bot: None,
            run_chat: None,
            setup_run_bot: None,
            setup_approval_run: false,
            setup_approval_active: false,
            setup_question_reply_draft: SetupQuestionReplyDraft::default(),
            setup_question_reply_focus: cx.focus_handle(),
            setup_question_reply: None,
            status: None,
            free_text_question: None,
            focus_pending: true,
        };
        // A queue survives restarts. Resume its oldest runnable turn once the
        // shell exists; a paused turn waits for the person.
        if !shell.workspace.queue.is_empty() {
            shell.start_next_queued(cx);
        }
        shell
    }

    pub(crate) fn persist_workspace(&self) {
        if let Err(error) = self.storage.save(&self.workspace, &self.settings) {
            eprintln!("failed to save Octelis desktop state: {error:#}");
        }
    }
    pub(crate) fn running(&self) -> bool {
        self.status.is_some() && self.run_bot.is_some()
    }

    /// Whether the chat on screen is the one the live run belongs to. A run
    /// keeps going while the person reads another chat; its Stop control and
    /// status strip only appear where the run actually writes.
    pub(crate) fn running_here(&self) -> bool {
        self.running() && self.run_chat == Some(self.workspace.chat().id)
    }

    /// Whether the composer's Send can steer the run in flight.
    pub(crate) fn can_steer(&self) -> bool {
        self.run_chat
            .filter(|chat| {
                self.workspace
                    .chats
                    .get(self.workspace.selected)
                    .map(|c| c.id)
                    == Some(*chat)
            })
            .map(|chat| self.engine.can_steer(chat))
            .unwrap_or(false)
    }

    // ---- selection -------------------------------------------------------

    pub(crate) fn select_chat(&mut self, index: usize, cx: &mut Context<Self>) {
        self.page = Page::Chat;
        self.stash_draft();
        self.workspace.select(index);
        self.searching = false;
        self.search.clear();
        self.panel_picker.open = false;
        self.restore_draft();
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Keep the text with the chat it was written for before switching.
    pub(crate) fn stash_draft(&mut self) {
        let chat_id = self.workspace.chat().id;
        if self.draft.is_empty() {
            self.drafts.remove(&chat_id);
        } else {
            self.drafts.insert(chat_id, self.draft.clone());
        }
    }

    /// Bring back the draft that belongs to the newly selected chat.
    pub(crate) fn restore_draft(&mut self) {
        let chat_id = self.workspace.chat().id;
        self.draft = self.drafts.remove(&chat_id).unwrap_or_default();
    }

    /// Forget the current draft once it has been sent.
    pub(crate) fn clear_draft(&mut self) {
        self.draft.clear();
        let chat_id = self.workspace.chat().id;
        self.drafts.remove(&chat_id);
        self.draft_attachments.remove(&chat_id);
    }

    /// Whether the transcript is close enough to the bottom to keep following
    /// new output. A reader who scrolled up owns the viewport.
    pub(crate) fn follows_bottom(&self) -> bool {
        let offset = self.scroll.offset();
        let max = self.scroll.max_offset();
        (max.y - offset.y) <= px(metrics::SPACE_5)
    }

    /// Scroll only when the person was already reading the latest message.
    pub(crate) fn scroll_if_following(&self) {
        if self.follows_bottom() {
            self.scroll.scroll_to_bottom();
        }
    }

    /// The sidebar row for a bot, or a room, by title.
    pub(crate) fn add_skill(
        &mut self,
        name: &str,
        source: &std::path::Path,
        cx: &mut Context<Self>,
    ) {
        let data_dir = self.engine.data_dir().clone();
        let name = name.to_string();
        let source = source.to_path_buf();
        self.skills_loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    crate::infrastructure::skills::skill_add(&data_dir, &name, &source)?;
                    Ok::<_, std::io::Error>(crate::infrastructure::skills::discover())
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.skills_loading = false;
                match result {
                    Ok(skills) => {
                        shell.skills = skills;
                        shell.skills_loaded = true;
                        shell.skills_error = None;
                        shell.pending_skill_remove = None;
                    }
                    Err(error) => {
                        shell.skills_error =
                            Some(format!("Impossible d’ajouter ce skill : {error}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn remove_skill(&mut self, name: &str, cx: &mut Context<Self>) {
        let data_dir = self.engine.data_dir().clone();
        let name = name.to_string();
        let remove_name = name.clone();
        self.skills_loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    crate::infrastructure::skills::skill_remove(&data_dir, &remove_name)?;
                    Ok::<_, std::io::Error>(crate::infrastructure::skills::discover())
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.skills_loading = false;
                match result {
                    Ok(skills) => {
                        shell.skills = skills;
                        shell.skills_loaded = true;
                        shell.skills_error = None;
                        shell.pending_skill_remove = None;
                        if shell.selected_skill.as_deref() == Some(name.as_str()) {
                            shell.selected_skill = None;
                        }
                    }
                    Err(error) => {
                        shell.skills_error =
                            Some(format!("Impossible de retirer ce skill : {error}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn show_plugins(&mut self, cx: &mut Context<Self>) {
        self.show_plugin_page(Page::plugins_default(), cx);
    }

    pub(crate) fn show_skills(&mut self, cx: &mut Context<Self>) {
        self.show_plugin_page(Page::Skills, cx);
    }

    pub(crate) fn show_connectors(&mut self, cx: &mut Context<Self>) {
        self.show_plugin_page(Page::Connectors, cx);
    }

    fn show_plugin_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.dialog = None;
        self.panel_picker.open = false;
        if page == Page::Connectors {
            self.load_composio_state(cx);
        }
        if page == Page::Skills && !self.skills_loaded && !self.skills_loading {
            self.skills_loading = true;
            cx.spawn(async move |this, cx| {
                let skills = cx
                    .background_executor()
                    .spawn(async move { crate::infrastructure::skills::discover() })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.skills = skills;
                    shell.skills_loaded = true;
                    shell.skills_loading = false;
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub(crate) fn chat_index_for_bot(&self, bot: u32) -> Option<usize> {
        self.workspace
            .chats
            .iter()
            .position(|chat| chat.bot == Some(bot))
    }
}

impl Shell {
    fn load_composio_state(&mut self, cx: &mut Context<Self>) {
        if self.composio_loading {
            return;
        }
        self.composio_loading = true;
        self.composio_error = None;
        let engine = Arc::clone(&self.engine);
        let query = self.composio_query.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let operation_engine = Arc::clone(&engine);
                    crate::application::engine::Engine::run_composio(async move {
                        let status = aucteris_runtime_proto::ComposioStatus {
                            configured: operation_engine.composio_configured()?,
                            runtime_tools_available: operation_engine
                                .composio_runtime_tools_available(),
                        };
                        let (catalog, accounts) = if status.configured {
                            let (catalog, accounts) = tokio::join!(
                                operation_engine.composio_catalog(&query),
                                operation_engine.composio_accounts()
                            );
                            (catalog?, accounts?)
                        } else {
                            (Vec::new(), Vec::new())
                        };
                        Ok((status, catalog, accounts))
                    })
                    .await
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.composio_loading = false;
                match result {
                    Ok((status, catalog, accounts)) => {
                        shell.composio_loaded = true;
                        shell.composio_status = status;
                        shell.composio_catalog = catalog
                            .into_iter()
                            .map(|item| aucteris_runtime_proto::ComposioToolkit {
                                slug: item.slug,
                                name: item.name,
                                publisher: item.publisher,
                                description: item.description,
                                logo: item.logo,
                                no_auth: item.no_auth,
                            })
                            .collect();
                        shell.composio_accounts = accounts
                            .into_iter()
                            .map(|item| aucteris_runtime_proto::ComposioAccount {
                                id: item.id,
                                toolkit_slug: item.toolkit_slug,
                                status: item.status,
                                label: item.label,
                            })
                            .collect();
                    }
                    Err(error) => {
                        shell.composio_catalog.clear();
                        shell.composio_accounts.clear();
                        shell.composio_error =
                            Some(format!("Impossible de charger les connecteurs : {error:#}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn refresh_composio(&mut self, cx: &mut Context<Self>) {
        self.load_composio_state(cx);
    }

    pub(crate) fn save_composio_key(&mut self, cx: &mut Context<Self>) {
        if self.composio_key_busy {
            return;
        }
        let key = std::mem::take(&mut self.composio_key_input);
        if key.trim().is_empty() {
            self.composio_error = Some("Saisissez une clé Platform Composio.".into());
            cx.notify();
            return;
        }
        self.composio_key_busy = true;
        self.composio_error = None;
        let engine = Arc::clone(&self.engine);
        cx.spawn(async move |this, cx| {
            let key = zeroize::Zeroizing::new(key);
            let result = cx
                .background_executor()
                .spawn(async move {
                    let operation_engine = Arc::clone(&engine);
                    crate::application::engine::Engine::run_composio(async move {
                        operation_engine.configure_composio(&key).await
                    })
                    .await
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.composio_key_busy = false;
                match result {
                    Ok(()) => {
                        shell.composio_status.configured = true;
                        shell.composio_error = None;
                    }
                    Err(error) => {
                        shell.composio_error = Some(format!("Clé non enregistrée : {error:#}"))
                    }
                }
                shell.load_composio_state(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn remove_composio_key(&mut self, cx: &mut Context<Self>) {
        if self.composio_key_busy {
            return;
        }
        self.composio_key_busy = true;
        let engine = Arc::clone(&self.engine);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { engine.remove_composio() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.composio_key_busy = false;
                match result {
                    Ok(()) => {
                        shell.composio_status.configured = false;
                        shell.composio_catalog.clear();
                        shell.composio_accounts.clear();
                        shell.composio_loaded = true;
                        shell.composio_error = None;
                    }
                    Err(error) => {
                        shell.composio_error =
                            Some(format!("Impossible de retirer la clé : {error:#}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn connect_composio(&mut self, toolkit_slug: String, cx: &mut Context<Self>) {
        let engine = Arc::clone(&self.engine);
        cx.spawn(async move |this, cx| {
            let request_engine = Arc::clone(&engine);
            let result = cx.background_executor().spawn(async move {
                let operation_engine = Arc::clone(&request_engine);
                crate::application::engine::Engine::run_composio(async move {
                    operation_engine.composio_connect(&toolkit_slug).await
                }).await
            }).await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(link) => {
                        cx.open_url(&link.url);
                        shell.composio_error = Some("Terminez la connexion dans votre navigateur. Octelis actualisera son état automatiquement.".into());
                        if let Some(account_id) = link.connected_account_id {
                            let engine = Arc::clone(&shell.engine);
                            cx.spawn(async move |this, cx| {
                                let result = cx.background_executor().spawn(async move {
                                    let operation_engine = Arc::clone(&engine);
                                    crate::application::engine::Engine::run_composio(async move {
                                        operation_engine.wait_for_composio_account(&account_id).await
                                    }).await
                                }).await;
                                let _ = this.update(cx, |shell, cx| {
                                    match result {
                                        Ok(Some(account)) if account.status.eq_ignore_ascii_case("active") => shell.composio_error = None,
                                        Ok(Some(_)) => shell.composio_error = Some("La connexion au service a échoué.".into()),
                                        Ok(None) => shell.composio_error = Some("La connexion n’a pas été terminée à temps. Vous pouvez actualiser l’état plus tard.".into()),
                                        Err(error) => shell.composio_error = Some(format!("Impossible de vérifier la connexion : {error:#}")),
                                    }
                                    shell.load_composio_state(cx);
                                    cx.notify();
                                });
                            }).detach();
                        } else { shell.load_composio_state(cx); }
                    }
                    Err(error) => shell.composio_error = Some(format!("Impossible de créer le lien : {error:#}")),
                }
                cx.notify();
            });
        }).detach();
    }

    pub(crate) fn disconnect_composio(&mut self, account_id: String, cx: &mut Context<Self>) {
        self.composio_pending_disconnect = None;
        let engine = Arc::clone(&self.engine);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let operation_engine = Arc::clone(&engine);
                    crate::application::engine::Engine::run_composio(async move {
                        operation_engine.composio_disconnect(&account_id).await
                    })
                    .await
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if let Err(error) = result {
                    shell.composio_error =
                        Some(format!("Impossible de déconnecter ce compte : {error:#}"));
                }
                shell.load_composio_state(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn search_composio(&mut self, query: String, cx: &mut Context<Self>) {
        self.composio_query = query.clone();
        self.composio_catalog.clear();
        if !self.composio_status.configured {
            cx.notify();
            return;
        }
        self.composio_loading = true;
        let engine = Arc::clone(&self.engine);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let request_query = query.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let operation_engine = Arc::clone(&engine);
                    crate::application::engine::Engine::run_composio(async move {
                        operation_engine.composio_catalog(&request_query).await
                    })
                    .await
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.composio_query != query {
                    return;
                }
                shell.composio_loading = false;
                match result {
                    Ok(catalog) => {
                        shell.composio_catalog = catalog
                            .into_iter()
                            .map(|item| aucteris_runtime_proto::ComposioToolkit {
                                slug: item.slug,
                                name: item.name,
                                publisher: item.publisher,
                                description: item.description,
                                logo: item.logo,
                                no_auth: item.no_auth,
                            })
                            .collect();
                        shell.composio_error = None;
                    }
                    Err(error) => {
                        shell.composio_error = Some(format!(
                            "Impossible de rechercher les connecteurs : {error:#}"
                        ))
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.focus_pending {
            self.focus_pending = false;
            window.focus(&self.focus, cx);
        }
        let theme = Theme::of(cx).clone();

        let sidebar = self.view_sidebar(&theme, cx);
        let chat = match self.page {
            Page::Chat => self.view_chat(&theme, window, cx),
            Page::Skills => self.skills_page(&theme, cx),
            Page::Connectors => self.connectors_page(&theme, cx),
        };
        let create_menu = self.view_create_menu(&theme, cx);
        let context_menu = self.view_context_menu(&theme, cx);
        let overlay = self.view_overlay(&theme, cx);
        let panel_popovers = self.view_panel_popovers(&theme, cx);
        let show_panel = show_right_panel(self.panel_open, f32::from(window.bounds().size.width));
        let main_pane = div()
            .flex_1()
            .min_w_0()
            .mt(px(metrics::SPACE_2))
            .mb(px(metrics::SPACE_2))
            .ml(px(metrics::SPACE_2))
            .when(!show_panel, |this| this.mr(px(metrics::SPACE_2)))
            .flex()
            .overflow_hidden()
            .rounded(px(metrics::RADIUS_CARD))
            .border_1()
            .border_color(theme.edge)
            .bg(theme.bg)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .child(chat),
            );

        let right_panel = show_panel.then(|| {
            div()
                .w(px(metrics::PANEL_WIDTH))
                .mt(px(metrics::SPACE_2))
                .mr(px(metrics::SPACE_2))
                .mb(px(metrics::SPACE_2))
                .ml(px(metrics::SPACE_2))
                .flex_shrink_0()
                .flex()
                .overflow_hidden()
                .rounded(px(metrics::RADIUS_CARD))
                .border_1()
                .border_color(theme.edge)
                .bg(theme.panel)
                .child(self.view_bot_panel(&theme, cx))
        });

        div()
            .id("root")
            .relative()
            .size_full()
            .flex()
            .overflow_hidden()
            .bg(theme.bg)
            .font_family(theme.font_sans.clone())
            .text_size(px(typo::BODY))
            .text_color(theme.ink)
            .on_key_down(cx.listener(Self::on_root_key))
            .when(!self.sidebar_collapsed, |this| this.child(sidebar))
            .child(main_pane)
            .children(right_panel)
            .children(create_menu)
            .children(context_menu)
            .children(overlay)
            .children(panel_popovers)
            .into_any_element()
    }
}

/// What a permission button says.
fn permission_label(choice: &PermissionChoice) -> String {
    match choice {
        PermissionChoice::Allow => "Autoriser une fois".to_string(),
        PermissionChoice::AllowAlways { scope } => match scope {
            Scope::Chat => "Toujours autoriser dans cette conversation".to_string(),
            Scope::Repo => "Toujours autoriser dans ce projet".to_string(),
            Scope::Pattern(pattern) => format!("Toujours autoriser pour {pattern}"),
        },
        PermissionChoice::Deny => "Refuser".to_string(),
    }
}

fn is_deny(choice: &PermissionChoice) -> bool {
    matches!(choice, PermissionChoice::Deny)
}

#[cfg(test)]
mod responsive_tests {
    use super::show_right_panel;
    use crate::presentation::theme::metrics;

    #[test]
    fn right_panel_collapses_below_workspace_threshold_without_changing_preference() {
        assert!(!show_right_panel(true, metrics::PANEL_COLLAPSE_WIDTH - 1.0));
        assert!(show_right_panel(true, metrics::PANEL_COLLAPSE_WIDTH));
        assert!(!show_right_panel(
            false,
            metrics::PANEL_COLLAPSE_WIDTH + 1.0
        ));
    }
}
#[cfg(test)]
mod permission_tests {
    use super::permission_label;
    use aucteris_harness::protocol::{PermissionChoice, Scope};

    #[test]
    fn permission_buttons_are_explicit_and_localized() {
        assert_eq!(
            permission_label(&PermissionChoice::Allow),
            "Autoriser une fois"
        );
        assert_eq!(permission_label(&PermissionChoice::Deny), "Refuser");
        assert_eq!(
            permission_label(&PermissionChoice::AllowAlways { scope: Scope::Chat }),
            "Toujours autoriser dans cette conversation"
        );
    }
}
