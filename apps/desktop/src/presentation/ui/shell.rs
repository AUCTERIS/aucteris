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
use crate::presentation::ui::dialog::{Dialog, PluginsFilter, ProviderPicker};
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

pub struct Shell {
    pub(crate) workspace: Workspace,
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
    /// Which family the Plugins settings page lists.
    pub(crate) plugins_filter: PluginsFilter,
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
            skills: crate::infrastructure::skills::discover(),
            plugins_filter: PluginsFilter::default(),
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
    pub(crate) fn chat_index_for_bot(&self, bot: u32) -> Option<usize> {
        self.workspace
            .chats
            .iter()
            .position(|chat| chat.bot == Some(bot))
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
        let chat = self.view_chat(&theme, window, cx);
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
