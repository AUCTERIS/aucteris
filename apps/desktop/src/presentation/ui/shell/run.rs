//! The run lifecycle: submit spawns the engine thread and consumes its
//! events on the UI task; stop/fail/finish settle the workspace state.

use std::sync::Arc;

use gpui::{Context, Window};

use aucteris_harness::protocol::{PermissionChoice, PermissionKind};

use super::Shell;
use super::{is_deny, permission_label};
use crate::application::engine::{self, Action, EngineEvent};
use crate::domain::model::{self, Author, Message, Part, Presence, QueuedRun};

impl Shell {
    // ---- the run ---------------------------------------------------------

    /// Send the composer's contents to whoever should answer.
    pub(crate) fn submit(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let draft_text = self.draft.trim().to_string();
        let attachments = self
            .draft_attachments
            .get(&self.workspace.chat().id)
            .cloned()
            .unwrap_or_default();
        if draft_text.is_empty() && attachments.is_empty() {
            return;
        }
        let user_text = if draft_text.is_empty() {
            "Please review the attached files.".to_string()
        } else {
            draft_text
        };
        let prompt = if attachments.is_empty() {
            user_text.clone()
        } else {
            format!(
                "{user_text}\n\nAttached files (open these original files):\n{}",
                attachments
                    .iter()
                    .map(|path| format!("- {path}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        };
        let mut user_parts = vec![Part::Text(user_text.clone())];
        user_parts.extend(
            attachments
                .iter()
                .cloned()
                .map(|path| Part::Attachment { path }),
        );
        // A question offering free text takes the next line typed here.
        if let Some((request, index)) = self.free_text_question.take() {
            self.clear_draft();
            self.engine
                .answer_question(request, index, Vec::new(), Some(prompt.clone()));
            self.mark_question(request, index, prompt);
            cx.notify();
            return;
        }
        // A live run that supports steering takes the prompt as an injection
        // into the same turn. Otherwise the turn waits in the bot's FIFO
        // instead of being rejected: only one run is live at a time.
        if self.running() {
            let chat_id = self.workspace.chat().id;
            if self.run_chat == Some(chat_id)
                && self.engine.can_steer(chat_id)
                && self.engine.steer(chat_id, prompt.clone())
            {
                self.clear_draft();
                self.workspace.chat_mut().messages.push(Message {
                    author: Author::You,
                    bot: None,
                    parts: user_parts.clone(),
                    time: model::timestamp_now(),
                    streaming: false,
                    duration_ms: None,
                    started_at: None,
                    activity_expanded: false,
                    stopped: false,
                    steered: true,
                });
                self.workspace.replace_last_preview();
                cx.notify();
            } else if let Some(bot_id) = self.workspace.responder() {
                self.enqueue_turn(chat_id, bot_id, prompt, user_text, attachments, cx);
                self.clear_draft();
                self.persist_workspace();
            }
            return;
        }
        let Some(bot_id) = self.workspace.responder() else {
            self.workspace.chat_mut().messages.push(Message {
                author: Author::System,
                bot: None,
                parts: vec![Part::Text(
                    "No bot in this room can answer — add one first.".to_string(),
                )],
                time: model::timestamp_now(),
                streaming: false,
                duration_ms: None,
                started_at: None,
                activity_expanded: false,
                stopped: false,
                steered: false,
            });
            self.workspace.replace_last_preview();
            self.persist_workspace();
            cx.notify();
            return;
        };
        let chat_id = self.workspace.chat().id;
        self.clear_draft();
        self.start_run(chat_id, bot_id, prompt, attachments, user_parts, cx);
    }
    /// Start one turn in `chat_id`. Selection follows the run so the reply
    /// is visible; queued turns reuse this path unchanged.
    #[allow(clippy::too_many_arguments)]
    fn start_run(
        &mut self,
        chat_id: u32,
        bot_id: u32,
        prompt: String,
        attachments: Vec<String>,
        user_parts: Vec<Part>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self
            .workspace
            .chats
            .iter()
            .position(|chat| chat.id == chat_id)
        else {
            return false;
        };
        self.stash_draft();
        self.workspace.selected = index;
        self.restore_draft();
        let Some(bot) = self.workspace.bot(bot_id) else {
            return false;
        };
        let run_config = engine::BotRunConfig {
            bot_id: bot.id,
            runtime: bot.runtime.to_string(),
            folder: bot.folder.to_string(),
            folder_grants: bot.folder_grants.clone(),
            instructions: bot.instructions.to_string(),
            attachments: attachments.clone(),
            resume: self.workspace.chats[index].session_id.clone(),
            sandbox: bot.sandbox,
        };
        let bot_id = bot.id;
        if !engine::Engine::runtime_usable(&run_config.runtime) {
            let label = self.engine.runtime_label(&run_config.runtime);
            self.workspace.chat_mut().messages.push(Message {
                author: Author::Bot,
                bot: Some(bot_id),
                parts: vec![Part::Text(format!(
                    "Run failed: {label} is not installed or not on PATH."
                ))],
                time: model::timestamp_now(),
                streaming: false,
                duration_ms: None,
                started_at: None,
                activity_expanded: false,
                stopped: false,
                steered: false,
            });
            self.workspace.replace_last_preview();
            self.persist_workspace();
            cx.notify();
            return false;
        }

        let chat = self.workspace.chat_mut();
        chat.messages.push(Message {
            author: Author::You,
            bot: None,
            parts: user_parts,
            time: model::timestamp_now(),
            streaming: false,
            duration_ms: None,
            started_at: None,
            activity_expanded: false,
            stopped: false,
            steered: false,
        });
        chat.messages.push(Message {
            author: Author::Bot,
            bot: Some(bot_id),
            parts: Vec::new(),
            time: model::timestamp_now(),
            streaming: true,
            duration_ms: None,
            started_at: Some(std::time::Instant::now()),
            activity_expanded: false,
            stopped: false,
            steered: false,
        });
        if let Some(bot) = self.workspace.bot_mut(bot_id) {
            bot.presence = Presence::Working;
            bot.activity = "Starting…".into();
        }
        self.workspace.replace_last_preview();
        self.status = Some("Starting…".into());
        self.run_bot = Some(bot_id);
        self.run_chat = Some(chat_id);
        // Any previous run's consumer is cancelled by dropping its task
        // handle; only one run is ever live, so this is just belt-and-braces.
        self.run_task = None;
        self.scroll.scroll_to_bottom();
        self.persist_workspace();

        let engine = Arc::clone(&self.engine);
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        std::thread::spawn(move || engine.run_prompt(chat_id, run_config, prompt, sender));

        self.run_task = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = receiver.recv().await {
                let applied = this.update(cx, |shell, cx| {
                    match event {
                        EngineEvent::Action(action) => shell.apply(action, cx),
                        EngineEvent::SessionId(session_id) => {
                            shell.workspace.chat_mut().session_id = Some(session_id);
                            shell.persist_workspace();
                        }
                        EngineEvent::Permission {
                            id,
                            kind,
                            summary,
                            choices,
                            tool_call_id: _,
                        } => {
                            let (title, mut detail) = permission_copy(&kind, &summary);
                            let folder_offer = folder_offer(&shell.workspace, bot_id, &kind);
                            // Persisted grants are managed only from the bot
                            // permission center; never let runtime-provided
                            // AllowAlways silently mutate its own grant store.
                            let mut buttons: Vec<_> = choices
                                .iter()
                                .filter(|choice| {
                                    !matches!(choice, PermissionChoice::AllowAlways { .. })
                                })
                                .map(|choice| (permission_label(choice), choice.clone()))
                                .collect();
                            if !choices.iter().any(is_deny) {
                                buttons.push((
                                    permission_label(
                                        &aucteris_harness::protocol::PermissionChoice::Deny,
                                    ),
                                    aucteris_harness::protocol::PermissionChoice::Deny,
                                ));
                            }
                            let grant_folder_choice = match folder_offer {
                                FolderOffer::Grant(folder) => {
                                    detail.push_str(&format!(
                                        "\n{}{folder}",
                                        model::GRANT_FOLDER_MARKER
                                    ));
                                    let index = buttons.len();
                                    buttons.push((
                                        "Ajouter ce dossier avec les droits choisis".to_string(),
                                        aucteris_harness::protocol::PermissionChoice::Allow,
                                    ));
                                    Some(index)
                                }
                                FolderOffer::Unsupported => {
                                    detail.push_str(
                                        "\nCe runtime ne garantit pas la limitation aux dossiers choisis : l'autorisation reste ponctuelle.",
                                    );
                                    None
                                }
                                FolderOffer::NotApplicable => None,
                            };
                            shell.waiting(Part::Approval {
                                kicker: "Autorisation".to_string(),
                                title,
                                detail,
                                request: Some(id),
                                choices: buttons,
                                grant_folder_choice,
                                resolved: None,
                            });
                            shell.set_waiting("Waiting for your approval…", cx);
                        }
                        EngineEvent::Questions { id, questions } => {
                            let count = questions.len();
                            for (index, question) in questions.into_iter().enumerate() {
                                let header = if question.header.trim().is_empty() {
                                    format!("Question {}", index + 1)
                                } else {
                                    question.header
                                };
                                shell.waiting(Part::Question {
                                    request: id,
                                    index,
                                    header,
                                    question: question.question,
                                    options: question.options,
                                    multi_select: question.multi_select,
                                    allow_free_text: question.allow_free_text,
                                    secret: question.secret,
                                    selected: Vec::new(),
                                    resolved: None,
                                });
                            }
                            shell.set_waiting(
                                &format!("Waiting for your answer · {count} question(s)"),
                                cx,
                            );
                        }
                        EngineEvent::Finished(Ok(())) => {
                            shell.finish_run(cx);
                            return false;
                        }
                        EngineEvent::Finished(Err(error)) => {
                            shell.fail_run(error, cx);
                            return false;
                        }
                    }
                    true
                });
                if !matches!(applied, Ok(true)) {
                    return;
                }
            }
        }));
        cx.notify();
        true
    }

    /// Accept a turn while the bot is busy. The note goes to the chat that
    /// accepted it; the turn itself starts later, untouched.
    fn enqueue_turn(
        &mut self,
        chat_id: u32,
        bot_id: u32,
        prompt: String,
        text: String,
        attachments: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let id = self
            .workspace
            .queue
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or(0)
            + 1;
        let owner = self
            .run_chat
            .and_then(|id| self.workspace.chats.iter().find(|chat| chat.id == id))
            .map(|chat| chat.title.to_string())
            .unwrap_or_else(|| "another chat".to_string());
        let name = self
            .workspace
            .bot(bot_id)
            .map(|bot| bot.name.to_string())
            .unwrap_or_else(|| "this bot".to_string());
        self.workspace.queue.push(QueuedRun {
            id,
            bot: bot_id,
            chat: chat_id,
            prompt,
            text,
            attachments,
            paused: false,
            created_at: model::timestamp_now().to_string(),
        });
        if let Some(chat) = self
            .workspace
            .chats
            .iter_mut()
            .find(|chat| chat.id == chat_id)
        {
            chat.messages.push(Message {
                author: Author::System,
                bot: None,
                parts: vec![Part::Text(format!(
                    "Queued for {name}: the run in “{owner}” is still active. This turn starts automatically when it finishes."
                ))],
                time: model::timestamp_now(),
                streaming: false,
                duration_ms: None,
                started_at: None,
                activity_expanded: false,
                stopped: false,
                steered: false,
            });
        }
        self.workspace.replace_preview_for(chat_id);
        cx.notify();
    }

    /// Pop the oldest non-paused turn and start it. Called when a run ends
    /// naturally; a stopped run leaves the queue for an explicit resume.
    pub(crate) fn start_next_queued(&mut self, cx: &mut Context<Self>) {
        while self.run_chat.is_none() {
            let Some(position) = self.workspace.queue.iter().position(|item| !item.paused) else {
                return;
            };
            let item = self.workspace.queue.remove(position);
            let mut parts = vec![Part::Text(item.text.clone())];
            parts.extend(
                item.attachments
                    .iter()
                    .cloned()
                    .map(|path| Part::Attachment { path }),
            );
            if self.start_run(
                item.chat,
                item.bot,
                item.prompt,
                item.attachments,
                parts,
                cx,
            ) {
                return;
            }
        }
    }

    /// Attach a card (approval, question) to the reply being streamed.
    pub(crate) fn waiting(&mut self, part: Part) {
        if let Some(message) = self.reply_mut() {
            message.push_part(part);
        }
    }

    /// The agent is blocked on the person: say so everywhere it shows.
    pub(crate) fn set_waiting(&mut self, status: &str, cx: &mut Context<Self>) {
        self.status = Some(status.to_string().into());
        if let Some(bot) = self.run_bot.and_then(|id| self.workspace.bot_mut(id)) {
            bot.presence = Presence::Waiting;
            bot.activity = status.to_string().into();
        }
        self.refresh_run_preview();
        if self.running_here() {
            self.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    /// Refresh the run chat's sidebar preview even when another chat is open.
    fn refresh_run_preview(&mut self) {
        if let Some(chat_id) = self.run_chat {
            self.workspace.replace_preview_for(chat_id);
        }
    }

    /// The bot reply being streamed. Last message is not necessarily it: a
    /// steer appends the user's own line while the answer is still open.
    /// The run's chat is addressed by id, not by selection.
    fn reply_mut(&mut self) -> Option<&mut Message> {
        let chat_id = self.run_chat?;
        self.workspace
            .chats
            .iter_mut()
            .find(|chat| chat.id == chat_id)?
            .messages
            .iter_mut()
            .rev()
            .find(|message| message.streaming)
    }

    fn apply(&mut self, action: Action, cx: &mut Context<Self>) {
        let bot_id = self.run_bot;
        match action {
            Action::Intent(activity) => {
                self.status = Some(activity.clone().into());
                if let Some(bot) = bot_id.and_then(|id| self.workspace.bot_mut(id)) {
                    bot.activity = activity.into();
                }
            }
            Action::Say(text) => {
                if let Some(message) = self.reply_mut() {
                    message.push_text(&text);
                }
            }
            Action::Thought(text) => {
                if let Some(message) = self.reply_mut() {
                    message.push_thought(&text);
                }
            }
            Action::Tool {
                icon,
                label,
                activity,
                detail,
            } => {
                self.status = Some(activity.clone().into());
                if let Some(bot) = bot_id.and_then(|id| self.workspace.bot_mut(id)) {
                    bot.activity = activity.into();
                }
                if let Some(message) = self.reply_mut() {
                    message.push_part(Part::Tool {
                        icon,
                        label,
                        detail,
                        done: false,
                        failed: false,
                        result: None,
                        duration_ms: None,
                        started_at: Some(std::time::Instant::now()),
                    });
                }
            }
            Action::ToolProgress { text, append } => {
                if let Some(message) = self.reply_mut()
                    && let Some(Part::Tool { result, .. }) = message
                        .parts
                        .iter_mut()
                        .rev()
                        .find(|part| matches!(part, Part::Tool { done: false, .. }))
                {
                    match result {
                        Some(slot) if append => slot.push_str(&text),
                        slot => *slot = Some(text),
                    }
                }
                cx.notify();
                return;
            }
            Action::Phase(phase) => {
                self.status = Some(phase.into());
                if let Some(bot) = bot_id.and_then(|id| self.workspace.bot_mut(id)) {
                    bot.activity = phase.into();
                }
                cx.notify();
                return;
            }
            Action::Files {
                path,
                added,
                removed,
                old_text,
                new_text,
            } => {
                let snapshot_fits = old_text.as_ref().is_none_or(|text| text.len() <= 1_000_000)
                    && new_text.len() <= 1_000_000;
                if let Some(message) = self.reply_mut() {
                    message.push_part(Part::Files {
                        path,
                        added,
                        removed,
                        old_text: snapshot_fits.then_some(old_text).flatten(),
                        new_text: snapshot_fits.then_some(new_text),
                        diff_expanded: false,
                        undo_error: None,
                        undone: false,
                    });
                }
            }
            Action::Settle(result) => {
                if let Some(message) = self.reply_mut() {
                    message.finish_last_tool(Some(result));
                }
            }
            Action::Error(text) => {
                if let Some(message) = self.reply_mut() {
                    message.push_text(&format!("\n\n{text}"));
                }
            }
            Action::Usage {
                input,
                output,
                context_limit,
            } => {
                let used = input.saturating_add(output);
                self.workspace.tokens_used = self.workspace.tokens_used.saturating_add(used);
                if let Some(limit) = context_limit {
                    self.workspace.tokens_cap = limit;
                }
                if let Some(bot) = bot_id.and_then(|id| self.workspace.bot_mut(id)) {
                    bot.tokens = bot.tokens.saturating_add(used);
                    if let Some(limit) = context_limit {
                        bot.context_limit = Some(limit);
                    }
                }
            }
            Action::ContextWindow { limit } => {
                self.workspace.tokens_cap = limit;
                if let Some(bot) = bot_id.and_then(|id| self.workspace.bot_mut(id)) {
                    bot.context_limit = Some(limit);
                }
            }
            Action::Compaction(status) => {
                let label = match status.as_str() {
                    "InProgress" => "Compacting context…",
                    "Completed" => "Context compacted",
                    "Failed" => "Context compaction failed",
                    "Cancelled" => "Context compaction cancelled",
                    _ => "Compacting context…",
                };
                self.status = Some(label.into());
                if let Some(bot) = bot_id.and_then(|id| self.workspace.bot_mut(id)) {
                    bot.activity = label.into();
                }
                cx.notify();
                return;
            }
        }
        self.refresh_run_preview();
        if self.running_here() {
            self.scroll_if_following();
        }
        cx.notify();
    }

    fn finish_run(&mut self, cx: &mut Context<Self>) {
        if let Some(message) = self.reply_mut() {
            message.finish_stream();
            message.finish_last_tool(None);
        }
        if let Some(bot_id) = self.run_bot
            && let Some(bot) = self.workspace.bot_mut(bot_id)
        {
            bot.presence = Presence::Resting;
            bot.activity = "Completed".into();
        }
        self.refresh_run_preview();
        self.run_bot = None;
        self.run_chat = None;
        self.free_text_question = None;
        self.close_cards();
        self.status = None;
        self.start_next_queued(cx);
        self.persist_workspace();
        cx.notify();
    }

    fn fail_run(&mut self, error: String, cx: &mut Context<Self>) {
        if let Some(message) = self.reply_mut() {
            message.finish_stream();
            if !error.trim().is_empty() {
                if !message.parts.is_empty() {
                    message.push_text("\n\n");
                }
                message.push_text(&format!("Run failed: {error}"));
            }
            message.fail_last_tool(Some("Run failed".into()));
        }
        if let Some(bot_id) = self.run_bot.take()
            && let Some(bot) = self.workspace.bot_mut(bot_id)
        {
            bot.presence = Presence::Resting;
            bot.activity = "Run failed".into();
        }
        self.refresh_run_preview();
        self.run_chat = None;
        self.free_text_question = None;
        self.close_cards();
        self.status = None;
        self.start_next_queued(cx);
        self.persist_workspace();
        cx.notify();
    }

    /// Stop the run in flight. The answer keeps whatever arrived, marked as
    /// stopped, so nothing already useful disappears.
    pub(crate) fn stop_run(&mut self, cx: &mut Context<Self>) {
        self.stop_run_without_persist(cx);
        self.persist_workspace();
    }

    pub(crate) fn stop_run_without_persist(&mut self, cx: &mut Context<Self>) {
        // Cancelling the consumer drops the event receiver, so nothing the
        // engine still emits can reach the workspace.
        self.run_task = None;
        if let Some(chat_id) = self.run_chat {
            self.engine.stop(chat_id);
        }
        if let Some(message) = self.reply_mut()
            && message.streaming
        {
            message.finish_stream();
            message.stopped = true;
            message.finish_last_tool(Some("Stopped".into()));
        }
        if let Some(bot_id) = self.run_bot.take()
            && let Some(bot) = self.workspace.bot_mut(bot_id)
        {
            bot.presence = Presence::Resting;
            bot.activity = "Stopped on request".into();
        }
        self.refresh_run_preview();
        self.run_chat = None;
        self.free_text_question = None;
        self.close_cards();
        self.status = None;
        cx.notify();
    }
}

fn permission_copy(kind: &PermissionKind, summary: &str) -> (String, String) {
    let opaque = |value: &str| {
        value.split_whitespace().any(|word| {
            let token =
                word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-' && ch != '_');
            token.starts_with("call-")
                || token.starts_with("toolu_")
                || (token.len() >= 32 && token.chars().filter(|ch| *ch == '-').count() >= 4)
        })
    };
    match kind {
        PermissionKind::Tool { name } => {
            let friendly = match name.to_ascii_lowercase().as_str() {
                "read" | "read_file" | "readfile" => Some("Lire un fichier"),
                "write" | "write_file" | "edit" | "apply_patch" => Some("Mettre à jour un fichier"),
                "bash" | "exec" | "shell" => Some("Exécuter une commande"),
                "web_search" | "websearch" | "search_web" => Some("Rechercher sur le web"),
                _ => None,
            };
            let title = if !opaque(summary) && !summary.trim().is_empty() {
                summary.trim().to_string()
            } else if let Some(label) = friendly {
                label.to_string()
            } else if !opaque(name) && !name.trim().is_empty() {
                format!("Utiliser {}", name.trim())
            } else {
                "Utiliser un outil connecté".to_string()
            };
            let detail = if !opaque(name) && !name.trim().is_empty() && friendly.is_none() {
                format!("{} demande la permission de continuer.", name.trim())
            } else {
                "Un outil connecté demande la permission.".to_string()
            };
            (title, detail)
        }
        PermissionKind::Command { cmdline } => (
            "Exécuter une commande".to_string(),
            if cmdline.trim().is_empty() {
                "L'agent souhaite exécuter une commande.".to_string()
            } else {
                cmdline.clone()
            },
        ),
        PermissionKind::FileWrite { path } => (
            "Mettre à jour un fichier".to_string(),
            format!("Cible d'écriture : {path}"),
        ),
    }
}

/// What an approval card can offer beyond a one-shot allow.
enum FolderOffer {
    /// An explicit folder the card can persist, when the runtime can enforce it.
    Grant(String),
    /// The target lives outside the workspace but this runtime cannot confine
    /// access to selected folders, so the card must not promise persistence.
    Unsupported,
    /// No extra folder is needed (target inside the private workspace).
    NotApplicable,
}

fn folder_offer(workspace: &model::Workspace, bot_id: u32, kind: &PermissionKind) -> FolderOffer {
    let Some(bot) = workspace.bot(bot_id) else {
        return FolderOffer::NotApplicable;
    };
    let PermissionKind::FileWrite { path } = kind else {
        return FolderOffer::NotApplicable;
    };
    let target = std::path::Path::new(path);
    let Some(parent) = target
        .parent()
        .and_then(|parent| parent.canonicalize().ok())
    else {
        return FolderOffer::NotApplicable;
    };
    let private = crate::infrastructure::storage::expand_home(&bot.folder)
        .canonicalize()
        .unwrap_or_else(|_| crate::infrastructure::storage::expand_home(&bot.folder));
    if parent.starts_with(private) {
        return FolderOffer::NotApplicable;
    }
    if bot.sandbox != aucteris_harness::protocol::SandboxLevel::WorkspaceWrite {
        return FolderOffer::NotApplicable;
    }
    if !engine::Engine::supports_scoped_folders(&bot.runtime) {
        return FolderOffer::Unsupported;
    }
    let value = parent.to_string_lossy().to_string();
    if bot.allowed_folders.iter().any(|root| root == &value) {
        return FolderOffer::NotApplicable;
    }
    FolderOffer::Grant(value)
}
#[cfg(test)]
mod permission_copy_tests {
    use super::permission_copy;
    use aucteris_harness::protocol::PermissionKind;

    #[test]
    fn file_write_card_shows_the_full_target_path() {
        let (title, detail) = permission_copy(
            &PermissionKind::FileWrite {
                path: "/home/me/project/src/main.rs".to_string(),
            },
            "",
        );
        assert_eq!(title, "Mettre à jour un fichier");
        assert!(detail.contains("/home/me/project/src/main.rs"));
    }

    #[test]
    fn command_card_shows_the_exact_command() {
        let (title, detail) = permission_copy(
            &PermissionKind::Command {
                cmdline: "rm -rf build".to_string(),
            },
            "",
        );
        assert_eq!(title, "Exécuter une commande");
        assert_eq!(detail, "rm -rf build");
    }
}
