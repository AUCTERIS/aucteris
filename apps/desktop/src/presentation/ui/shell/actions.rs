//! Workspace mutations that are not part of a run: team membership,
//! bot panel settings, panel/appearance toggles.

use gpui::{Context, PathPromptOptions, Window};
use std::path::{Path, PathBuf};

use crate::domain::model::{self, AppearancePreference, Author, Bot, Chat, Part, Presence};
use crate::presentation::theme::Theme;
use crate::presentation::ui::dialog::BotFormSubmission;
use aucteris_harness::protocol::SandboxLevel;

use super::Shell;
use super::run::{setup_question_awaits_answer, setup_question_has_answer};

impl Shell {
    pub(crate) fn reply_to_setup_question(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self.workspace.chats.get(chat_index) else {
            return;
        };
        let Some(Part::SetupQuestion { answer: None, .. }) = chat
            .messages
            .get(message_index)
            .and_then(|message| message.parts.get(part_index))
        else {
            return;
        };
        let Some(bot_id) = chat.bot else {
            return;
        };
        if self.running()
            || self
                .workspace
                .bot(bot_id)
                .is_none_or(|bot| bot.setup_status != model::BotSetupStatus::InterviewInProgress)
        {
            return;
        }
        let chat_id = chat.id;
        self.setup_question_reply_draft
            .open(chat_id, message_index, part_index);
        if self.workspace.selected != chat_index {
            self.select_chat(chat_index, cx);
        }
        cx.notify();
    }

    /// Send the answer typed inside a setup question card through the setup
    /// interview. The ordinary composer draft and its attachments are left
    /// exactly as they were.
    pub(crate) fn submit_setup_question_reply(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat_id) = self.workspace.chats.get(chat_index).map(|chat| chat.id) else {
            return;
        };
        if !self
            .setup_question_reply_draft
            .can_submit(chat_id, message_index, part_index)
        {
            return;
        }
        // Steering only works inside the chat that owns the live run.
        if self.running() && self.run_chat != Some(chat_id) {
            return;
        }
        if self.workspace.selected != chat_index {
            self.select_chat(chat_index, cx);
        }
        let Some(message) = self
            .workspace
            .chats
            .get(chat_index)
            .and_then(|chat| chat.messages.get(message_index))
        else {
            return;
        };
        if !setup_question_awaits_answer(message, part_index) {
            cx.notify();
            return;
        }
        let answer = self.setup_question_reply_draft.text().trim().to_string();
        let composer_draft = std::mem::take(&mut self.draft);
        let composer_attachments = self.draft_attachments.remove(&chat_id);
        self.draft = answer;
        self.setup_question_reply = Some((chat_id, message_index, part_index));
        self.submit(window, cx);
        self.draft = composer_draft;
        if let Some(attachments) = composer_attachments {
            self.draft_attachments.insert(chat_id, attachments);
        }
        let answered = self
            .workspace
            .chats
            .get(chat_index)
            .and_then(|chat| chat.messages.get(message_index))
            .is_some_and(|message| setup_question_has_answer(message, part_index));
        if answered {
            window.focus(&self.focus.clone(), cx);
        } else {
            // Nothing was accepted: keep the card open so the answer stays
            // recoverable instead of vanishing with the draft.
            self.setup_question_reply = None;
        }
        cx.notify();
    }

    pub(crate) fn cancel_setup_question_reply(&mut self, cx: &mut Context<Self>) {
        self.setup_question_reply_draft.cancel();
        cx.notify();
    }

    pub(crate) fn approve_bot_setup(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self.workspace.chats.get_mut(chat_index) else {
            return;
        };
        let Some(Part::SetupApproval { resolved }) = chat
            .messages
            .get_mut(message_index)
            .and_then(|message| message.parts.get_mut(part_index))
        else {
            return;
        };
        if resolved.is_some() {
            return;
        }
        *resolved = Some("Approved — saving profile".into());
        let Some(bot_id) = chat.bot else {
            return;
        };
        let mut review_index = None;
        for (index, message) in chat.messages.iter_mut().enumerate() {
            let is_setup_interview = message.author == Author::Bot
                && message.bot == Some(bot_id)
                && message.parts.iter().any(|part| match part {
                    Part::Text(text) => text.contains("AUCTERIS_PROFILE_REVIEW"),
                    _ => false,
                });
            if is_setup_interview {
                for part in &mut message.parts {
                    if let Part::Text(text) = part {
                        *text = text.replace("<!-- AUCTERIS_PROFILE_REVIEW -->", "");
                    }
                }
                review_index = Some(index);
            }
        }
        if let Some(index) = review_index
            && let Some(message) = chat.messages.get_mut(index)
        {
            message.parts.push(Part::Text(
                "\nApproved: please save the profile we just discussed.".into(),
            ));
        }
        self.setup_approval_run = true;
        self.persist_workspace();
        self.submit(window, cx);
    }

    pub(crate) fn request_bot_setup_changes(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self.workspace.chats.get_mut(chat_index) else {
            return;
        };
        let Some(Part::SetupApproval { resolved }) = chat
            .messages
            .get_mut(message_index)
            .and_then(|message| message.parts.get_mut(part_index))
        else {
            return;
        };
        if resolved.is_some() {
            return;
        }
        *resolved = Some("Changes requested".into());
        self.setup_approval_active = false;
        let Some(bot_id) = chat.bot else {
            return;
        };
        self.persist_workspace();
        if let Some(chat_index) = self.chat_index_for_bot(bot_id)
            && self.workspace.selected != chat_index
        {
            self.select_chat(chat_index, cx);
        }
        self.draft = "Please revise the proposed profile summary. I want these changes: ".into();
        self.stash_draft();
        let _ = window;
        cx.notify();
    }

    pub(crate) fn choose_bot_setup(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        continue_setup: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bot_id) = self
            .workspace
            .chats
            .get(chat_index)
            .and_then(|chat| chat.bot)
        else {
            return;
        };
        let Some(status) = self.workspace.bot(bot_id).map(|bot| bot.setup_status) else {
            return;
        };
        let Some((next, label)) = model::choose_bot_setup(status, continue_setup) else {
            return;
        };
        if continue_setup && self.running() {
            return;
        }
        let Some(Part::SetupChoice { resolved }) = self
            .workspace
            .chats
            .get_mut(chat_index)
            .and_then(|chat| chat.messages.get_mut(message_index))
            .and_then(|message| message.parts.get_mut(part_index))
        else {
            return;
        };
        if resolved.is_some() {
            return;
        }
        *resolved = Some(label.to_string());
        if let Some(bot) = self.workspace.bot_mut(bot_id) {
            bot.setup_status = next;
            if !continue_setup {
                bot.instructions = model::default_bot_instructions(&bot.role).into();
            }
        }
        self.persist_workspace();
        cx.notify();
        if continue_setup {
            self.start_bot_setup(bot_id, window, cx);
        }
    }

    pub(crate) fn add_allowed_folder(
        &mut self,
        bot_id: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bot) = self.workspace.bot(bot_id) else {
            return;
        };
        if bot.sandbox != aucteris_harness::protocol::SandboxLevel::WorkspaceWrite {
            return;
        }
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Allow folder access".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = prompt.await
                && let Some(path) = paths.pop()
            {
                let _ = this.update(cx, |this, cx| {
                    let Ok(path) = path.canonicalize() else {
                        return;
                    };
                    if !path.is_dir() {
                        return;
                    }
                    let Some(bot) = this.workspace.bot_mut(bot_id) else {
                        return;
                    };
                    let private = crate::infrastructure::storage::expand_home(&bot.folder)
                        .canonicalize()
                        .unwrap_or_else(|_| {
                            crate::infrastructure::storage::expand_home(&bot.folder)
                        });
                    if path.starts_with(&private) || private.starts_with(&path) {
                        return;
                    }
                    let value = path.to_string_lossy().to_string();
                    if bot.folder_grants.iter().any(|grant| grant.path == value) {
                        return;
                    }
                    this.dispatch(
                        crate::presentation::ui::action::UiAction::AddAllowedFolder {
                            bot: bot_id,
                            path: value,
                        },
                        cx,
                    );
                });
            }
        })
        .detach();
    }

    pub(crate) fn pick_attachments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chat_id = self.workspace.chat().id;
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach files".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.await {
                let paths: Vec<String> = paths
                    .into_iter()
                    .filter(|path| path.is_file())
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect();
                if !paths.is_empty() {
                    let _ = this.update(cx, |this, cx| {
                        let attachments = this.draft_attachments.entry(chat_id).or_default();
                        for path in paths {
                            if !attachments.contains(&path) {
                                attachments.push(path);
                            }
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn toggle_file_diff(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        cx: &mut Context<Self>,
    ) {
        if let Some(Part::Files { diff_expanded, .. }) = self
            .workspace
            .chats
            .get_mut(chat_index)
            .and_then(|chat| chat.messages.get_mut(message_index))
            .and_then(|message| message.parts.get_mut(part_index))
        {
            *diff_expanded = !*diff_expanded;
        }
        cx.notify();
    }

    pub(crate) fn open_file(&mut self, chat_index: usize, path: &str, cx: &mut Context<Self>) {
        let Some(bot_id) = self
            .workspace
            .chats
            .get(chat_index)
            .and_then(|chat| chat.bot.or_else(|| chat.members.first().copied()))
        else {
            return;
        };
        let Some(bot) = self.workspace.bots.iter().find(|bot| bot.id == bot_id) else {
            return;
        };
        let roots = std::iter::once(bot.folder.to_string())
            .chain(bot.allowed_folders.iter().cloned())
            .collect::<Vec<_>>();
        match confined_path(&roots, path, true) {
            Ok(file) => {
                cx.open_with_system(&file);
            }
            Err(error) => eprintln!("refused to open changed file: {error}"),
        }
    }

    pub(crate) fn toggle_thought(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        cx: &mut Context<Self>,
    ) {
        if let Some(Part::Thought { collapsed, .. }) = self
            .workspace
            .chats
            .get_mut(chat_index)
            .and_then(|chat| chat.messages.get_mut(message_index))
            .and_then(|message| message.parts.get_mut(part_index))
        {
            *collapsed = !*collapsed;
        }
        cx.notify();
    }

    pub(crate) fn toggle_activity(
        &mut self,
        chat_index: usize,
        message_index: usize,
        cx: &mut Context<Self>,
    ) {
        if let Some(message) = self
            .workspace
            .chats
            .get_mut(chat_index)
            .and_then(|chat| chat.messages.get_mut(message_index))
        {
            message.activity_expanded = !message.activity_expanded;
        }
        cx.notify();
    }

    pub(crate) fn save_bot(&mut self, form: BotFormSubmission, cx: &mut Context<Self>) {
        let selected_skills = form
            .skills
            .iter()
            .filter_map(|name| {
                self.skills
                    .iter()
                    .find(|skill| {
                        skill.installed_path.is_some() && skill.name.eq_ignore_ascii_case(name)
                    })
                    .map(|skill| skill.name.clone())
            })
            .collect::<Vec<_>>();
        if let Some(id) = form.target {
            if let Some(bot) = self.workspace.bot_mut(id) {
                bot.name = form.name.clone().into();
                bot.role = form.role.into();
                bot.personality = form.personality.into();
                bot.response_style = form.response_style.into();
                bot.working_method = form.working_method.into();
                bot.runtime = form.runtime.into();
                bot.instructions = form.instructions.into();
                bot.skills = selected_skills.clone();
                if self.composio_loaded {
                    bot.composio_connectors = form
                        .composio_connectors
                        .iter()
                        .filter(|slug| {
                            self.composio_accounts.iter().any(|account| {
                                account.status.eq_ignore_ascii_case("active")
                                    && account.toolkit_slug.eq_ignore_ascii_case(slug)
                            })
                        })
                        .cloned()
                        .collect();
                }
                bot.color = form.color;
                bot.mascot = form.mascot;
            }
            if let Some(chat) = self
                .workspace
                .chats
                .iter_mut()
                .find(|chat| chat.bot == Some(id))
            {
                chat.title = form.name.into();
            }
            cx.notify();
            return;
        }

        let id = self
            .workspace
            .bots
            .iter()
            .map(|bot| bot.id)
            .max()
            .unwrap_or(0)
            + 1;
        let chat_id = self
            .workspace
            .chats
            .iter()
            .map(|chat| chat.id)
            .max()
            .unwrap_or(0)
            + 1;
        let folder = crate::infrastructure::storage::AppStorage::bot_workspace_path(
            &crate::infrastructure::storage::AppStorage::data_dir(),
            id,
        );
        let welcome_text = format!(
            "Hi, I'm {}. I'm ready to help as your {}. Would you like to continue setting me up now?",
            form.name, form.role
        );
        self.workspace.bots.push(Bot {
            id,
            pinned: false,
            name: form.name.clone().into(),
            role: form.role.clone().into(),
            color: form.color,
            mascot: form.mascot,
            setup_status: model::BotSetupStatus::WelcomePending,
            runtime: form.runtime.into(),
            presence: Presence::Resting,
            activity: "Ready".into(),
            folder: folder.to_string_lossy().to_string().into(),
            allowed_folders: Vec::new(),
            folder_grants: Vec::new(),
            skills: selected_skills,
            composio_connectors: if self.composio_loaded {
                form.composio_connectors
                    .into_iter()
                    .filter(|slug| {
                        self.composio_accounts.iter().any(|account| {
                            account.status.eq_ignore_ascii_case("active")
                                && account.toolkit_slug.eq_ignore_ascii_case(slug)
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            },
            personality: form.personality.into(),
            response_style: form.response_style.into(),
            working_method: form.working_method.into(),
            instructions: form.instructions.into(),
            tokens: 0,
            context_limit: None,
            sandbox: SandboxLevel::WorkspaceWrite,
        });
        self.workspace.chats.push(Chat {
            id: chat_id,
            pinned: false,
            title: form.name.clone().into(),
            bot: Some(id),
            members: Vec::new(),
            messages: Vec::new(),
            preview: "Ready for your first task".into(),
            time: model::timestamp_now(),
            session_id: None,
        });
        self.workspace
            .chats
            .last_mut()
            .unwrap()
            .messages
            .push(model::Message {
                author: model::Author::Bot,
                bot: Some(id),
                parts: vec![
                    model::Part::Text(welcome_text),
                    model::Part::SetupChoice { resolved: None },
                ],
                time: model::timestamp_now(),
                steered: false,
                streaming: false,
                duration_ms: None,
                started_at: None,
                activity_expanded: false,
                stopped: false,
            });
        self.stash_draft();
        self.workspace.selected = self.workspace.chats.len() - 1;
        self.restore_draft();
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Create or update the team described by the dialog.
    pub(crate) fn save_team(
        &mut self,
        target: Option<u32>,
        title: String,
        members: Vec<u32>,
        cx: &mut Context<Self>,
    ) {
        if let Some(team_id) = target {
            if let Some(team) = self
                .workspace
                .chats
                .iter_mut()
                .find(|chat| chat.id == team_id)
            {
                team.title = title.into();
                team.members = members;
                team.preview = if team.members.is_empty() {
                    "Add bots to start this team".into()
                } else {
                    format!("{} bots in this team", team.members.len()).into()
                };
            }
            cx.notify();
            return;
        }
        let id = self
            .workspace
            .chats
            .iter()
            .map(|chat| chat.id)
            .max()
            .unwrap_or(0)
            + 1;
        self.workspace.chats.push(model::Chat {
            id,
            pinned: false,
            title: title.into(),
            bot: None,
            members: members.clone(),
            messages: Vec::new(),
            preview: if members.is_empty() {
                "Add bots to start this team".into()
            } else {
                format!("{} bots in this team", members.len()).into()
            },
            time: model::timestamp_now(),
            session_id: None,
        });
        self.stash_draft();
        self.workspace.selected = self.workspace.chats.len() - 1;
        self.restore_draft();
        self.panel_open = true;
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    pub(crate) fn add_bot_to_room(&mut self, room_id: u32, bot_id: u32, cx: &mut Context<Self>) {
        let Some(room) = self
            .workspace
            .chats
            .iter_mut()
            .find(|chat| chat.id == room_id && chat.is_room())
        else {
            return;
        };
        if !room.members.contains(&bot_id) {
            room.members.push(bot_id);
            room.preview = format!("{} bots in this team", room.members.len()).into();
            cx.notify();
        }
    }

    pub(crate) fn remove_bot_from_room(
        &mut self,
        room_id: u32,
        bot_id: u32,
        cx: &mut Context<Self>,
    ) {
        let Some(room) = self
            .workspace
            .chats
            .iter_mut()
            .find(|chat| chat.id == room_id && chat.is_room())
        else {
            return;
        };
        room.members.retain(|id| *id != bot_id);
        room.preview = if room.members.is_empty() {
            "Add bots to start this team".into()
        } else {
            format!("{} bots in this team", room.members.len()).into()
        };
        cx.notify();
    }
    // ---- bot panel actions ----------------------------------------------

    pub(crate) fn reset_usage(&mut self, bot_id: u32, cx: &mut Context<Self>) {
        if let Some(bot) = self.workspace.bot_mut(bot_id) {
            bot.tokens = 0;
        }
        cx.notify();
    }

    /// Take back a file edit or an out-of-chat change, in place.
    pub(crate) fn undo_part(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        cx: &mut Context<Self>,
    ) {
        let restore_root = self
            .workspace
            .chats
            .get(chat_index)
            .and_then(|chat| chat.bot.or_else(|| chat.members.first().copied()))
            .and_then(|id| self.workspace.bots.iter().find(|bot| bot.id == id))
            .map(|bot| {
                std::iter::once(bot.folder.to_string())
                    .chain(bot.allowed_folders.iter().cloned())
                    .collect::<Vec<_>>()
            });
        if let Some(chat) = self.workspace.chats.get_mut(chat_index)
            && let Some(message) = chat.messages.get_mut(message_index)
        {
            match message.parts.get_mut(part_index) {
                Some(Part::Files {
                    path,
                    old_text,
                    new_text,
                    undone,
                    undo_error,
                    ..
                }) => {
                    let result = restore_root
                        .as_deref()
                        .ok_or_else(|| "This conversation has no working folder.".to_string())
                        .and_then(|root| {
                            restore_file(root, path, old_text.as_deref(), new_text.as_deref())
                        });
                    match result {
                        Ok(()) => {
                            *undone = true;
                            *undo_error = None;
                        }
                        Err(error) => *undo_error = Some(error),
                    }
                }
                Some(Part::Note { undone, .. }) => {
                    *undone = true;
                }
                _ => {}
            }
        }
        cx.notify();
    }

    // ---- chrome ----------------------------------------------------------

    pub(crate) fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        self.panel_open = !self.panel_open;
        self.panel_picker.open = false;
        cx.notify();
    }

    pub(crate) fn toggle_appearance(&mut self, cx: &mut Context<Self>) {
        let preference = match self.appearance.toggled() {
            crate::presentation::theme::Appearance::Dark => AppearancePreference::Dark,
            crate::presentation::theme::Appearance::Light => AppearancePreference::Light,
        };
        self.set_appearance(preference, cx);
    }

    pub(crate) fn set_appearance(
        &mut self,
        preference: AppearancePreference,
        cx: &mut Context<Self>,
    ) {
        self.appearance = match preference {
            AppearancePreference::Dark => crate::presentation::theme::Appearance::Dark,
            AppearancePreference::Light => crate::presentation::theme::Appearance::Light,
        };
        self.settings.appearance = Some(preference);
        let current = Theme::of(cx);
        let font_sans = current.font_sans.clone();
        let font_mono = current.font_mono.clone();
        let mut theme = Theme::for_appearance(self.appearance);
        theme.font_sans = font_sans;
        theme.font_mono = font_mono;
        cx.set_global(theme);
        cx.notify();
    }
}

fn confined_path(roots: &[String], path: &str, must_exist: bool) -> Result<PathBuf, String> {
    let (primary, additional) = roots
        .split_first()
        .ok_or_else(|| "This conversation has no working folder.".to_string())?;
    let primary = crate::infrastructure::storage::expand_home(primary)
        .canonicalize()
        .map_err(|error| format!("Cannot resolve the private workspace: {error}"))?;
    let mut canonical_roots = vec![primary.clone()];
    canonical_roots.extend(additional.iter().filter_map(|root| {
        crate::infrastructure::storage::expand_home(root)
            .canonicalize()
            .ok()
    }));
    let root = &primary;
    let candidate = Path::new(path);
    let candidate = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    let resolved = if must_exist {
        candidate
            .canonicalize()
            .map_err(|error| format!("Cannot resolve the file: {error}"))?
    } else if candidate.exists() {
        candidate
            .canonicalize()
            .map_err(|error| format!("Cannot resolve the file: {error}"))?
    } else {
        let parent = candidate
            .parent()
            .ok_or_else(|| "The file path has no parent folder.".to_string())?;
        let parent = parent
            .canonicalize()
            .map_err(|error| format!("Cannot resolve the file folder: {error}"))?;
        parent.join(
            candidate
                .file_name()
                .ok_or_else(|| "The file path has no name.".to_string())?,
        )
    };
    if !canonical_roots
        .iter()
        .any(|root| resolved.starts_with(root))
    {
        return Err("The file is outside this bot’s approved folders.".into());
    }
    Ok(resolved)
}

fn restore_file(
    roots: &[String],
    path: &str,
    old_text: Option<&str>,
    new_text: Option<&str>,
) -> Result<(), String> {
    let target = confined_path(roots, path, false)?;
    let expected = new_text.ok_or_else(|| {
        "This change has no saved after-version, so it cannot be safely undone.".to_string()
    })?;
    let current = std::fs::read_to_string(&target)
        .map_err(|error| format!("Cannot read the current file: {error}"))?;
    if current != expected {
        return Err("The file changed again after this action. Nothing was overwritten.".into());
    }
    if let Some(previous) = old_text {
        std::fs::write(&target, previous)
            .map_err(|error| format!("Could not restore the previous file: {error}"))?;
    } else {
        std::fs::remove_file(&target)
            .map_err(|error| format!("Could not remove the created file: {error}"))?;
    }
    Ok(())
}
