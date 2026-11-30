//! Local UI persistence for bot profiles and plain chat history.

use crate::domain::model::{
    AppearancePreference, Author, Bot, BotSetupStatus, Chat, FolderGrant, MascotShape, Message,
    Mode, Part, Presence, QueuedRun, Settings, Workspace,
};
use aucteris_harness::protocol::{PermissionChoice, SandboxLevel};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize)]
struct PersistedWorkspace {
    bots: Vec<PersistedBot>,
    chats: Vec<PersistedChat>,
    tokens_used: u64,
    tokens_cap: u64,
    /// App-wide preferences. Absent in files written before settings were
    /// persisted: those load as `Settings::default()`.
    #[serde(default)]
    settings: PersistedSettings,
    /// Turns accepted while a run was busy. Absent in older files.
    #[serde(default)]
    queue: Vec<QueuedRun>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedSettings {
    #[serde(default)]
    mode: PersistedMode,
    #[serde(default)]
    appearance: Option<PersistedAppearance>,
    #[serde(default)]
    disabled_runtimes: Vec<String>,
    #[serde(default = "default_runtime")]
    default_runtime: String,
    #[serde(default = "default_send_on_enter")]
    send_on_enter: bool,
}

// Derived Default would bypass the serde field defaults and yield an
// empty runtime / send_on_enter=false for files with no settings at all.
impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            mode: PersistedMode::default(),
            appearance: None,
            disabled_runtimes: Vec::new(),
            default_runtime: default_runtime(),
            send_on_enter: default_send_on_enter(),
        }
    }
}

fn default_runtime() -> String {
    "codex".to_string()
}

fn default_send_on_enter() -> bool {
    true
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PersistedMode {
    #[default]
    Simple,
    Advanced,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PersistedAppearance {
    Dark,
    Light,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedBot {
    id: u32,
    #[serde(default)]
    pinned: bool,
    name: String,
    role: String,
    color: usize,
    mascot: String,
    #[serde(default)]
    setup_status: PersistedBotSetupStatus,
    runtime: String,
    folder: String,
    #[serde(default)]
    allowed_folders: Vec<String>,
    #[serde(default)]
    folder_grants: Vec<FolderGrant>,
    #[serde(default)]
    skills: Vec<String>,
    #[serde(default)]
    composio_connectors: Vec<String>,
    #[serde(default)]
    personality: String,
    #[serde(default)]
    response_style: String,
    #[serde(default)]
    working_method: String,
    instructions: String,
    tokens: u64,
    /// Absent in files written before context limits were tracked.
    #[serde(default)]
    context_limit: Option<u64>,
    /// Absent in files written before sandbox levels existed: those bots ran
    /// with everything allowed, so that is what they keep.
    #[serde(default = "full_access")]
    sandbox: SandboxLevel,
}

fn full_access() -> SandboxLevel {
    SandboxLevel::DangerFullAccess
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PersistedBotSetupStatus {
    WelcomePending,
    InterviewInProgress,
    #[default]
    Complete,
    Deferred,
    Retryable,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedChat {
    id: u32,
    #[serde(default)]
    pinned: bool,
    title: String,
    bot: Option<u32>,
    members: Vec<u32>,
    messages: Vec<PersistedMessage>,
    preview: String,
    time: String,
    #[serde(default)]
    session_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedMessage {
    author: String,
    bot: Option<u32>,
    /// Flattened fallback kept for readers of the pre-parts format. New files
    /// carry `parts`; this field stays populated so an older build can still
    /// show something meaningful.
    text: String,
    /// Rich message parts. Absent in files written before rich parts were
    /// persisted: those load as a single `Part::Text`.
    #[serde(default)]
    parts: Option<Vec<PersistedPart>>,
    time: String,
    #[serde(default)]
    duration_ms: Option<u64>,
    #[serde(default)]
    activity_expanded: bool,
    stopped: bool,
    /// Absent in files written before steering was marked.
    #[serde(default)]
    steered: bool,
}

/// Serializable mirror of [`Part`]. `Part::Tool::icon` is a `&'static str`
/// drawn from a fixed set of bundled glyphs, so it persists as a plain string
/// and is mapped back through [`icon_id`].
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PersistedPart {
    Text {
        text: String,
    },
    Attachment {
        path: String,
    },
    Thought {
        text: String,
        collapsed: bool,
    },
    Tool {
        icon: String,
        label: String,
        detail: Option<String>,
        done: bool,
        /// Absent in files written before tool failures were recorded.
        #[serde(default)]
        failed: bool,
        result: Option<String>,
        /// Absent in existing saved chats.
        #[serde(default)]
        duration_ms: Option<u64>,
    },
    Files {
        path: String,
        added: u32,
        removed: u32,
        #[serde(default)]
        old_text: Option<String>,
        #[serde(default)]
        new_text: Option<String>,
        #[serde(default)]
        diff_expanded: bool,
        #[serde(default)]
        undo_error: Option<String>,
        undone: bool,
    },
    Note {
        text: String,
        undone: bool,
    },
    SetupChoice {
        #[serde(default)]
        resolved: Option<String>,
    },
    SetupApproval {
        #[serde(default)]
        resolved: Option<String>,
    },
    SetupQuestion {
        question: String,
        #[serde(default)]
        answer: Option<String>,
    },
    Approval {
        kicker: String,
        title: String,
        detail: String,
        request: Option<u64>,
        choices: Vec<(String, PersistedApprovalChoice)>,
        #[serde(default)]
        grant_folder_choice: Option<usize>,
        resolved: Option<String>,
    },
    Question {
        request: u64,
        index: usize,
        header: String,
        question: String,
        options: Vec<String>,
        multi_select: bool,
        allow_free_text: bool,
        secret: bool,
        selected: Vec<String>,
        resolved: Option<String>,
    },
}

/// Read the original boolean approval choices as well as the newer, exact
/// permission decision (including scope) without invalidating saved chats.
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum PersistedApprovalChoice {
    Legacy(bool),
    Exact(PermissionChoice),
}

pub struct AppStorage {
    path: PathBuf,
}

/// Copy Aucteris state into the Octelis data directory on first launch.
///
/// The old directory is never moved or deleted: users can still recover from
/// it, and two installs pointed at the same base do not fight over the file.
/// Copying happens in a sibling staging directory and is renamed into place, so
/// an interrupted migration is retried instead of leaving partial state.
fn migrate_legacy_data_dir(base: &Path, target: &Path) {
    let legacy = base.join("aucteris");
    if target.exists() || !legacy.exists() {
        return;
    }
    let staging = base.join(".octelis-migrating");
    let _ = std::fs::remove_dir_all(&staging);
    if copy_tree(&legacy, &staging).is_err() {
        let _ = std::fs::remove_dir_all(&staging);
        return;
    }
    if std::fs::rename(&staging, target).is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let destination = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&source, &destination)?;
        } else {
            std::fs::copy(&source, &destination)?;
        }
    }
    Ok(())
}

impl AppStorage {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            path: data_dir.into().join("desktop-state.json"),
        }
    }

    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        let target = base.join("octelis");
        migrate_legacy_data_dir(&base, &target);
        target
    }

    pub fn bot_workspace_path(data_dir: &Path, bot_id: u32) -> PathBuf {
        data_dir.join("bot-workspaces").join(bot_id.to_string())
    }

    /// Load the persisted workspace and app settings. A missing or
    /// unreadable file yields empty defaults for both.
    pub fn load(&self) -> (Workspace, Settings) {
        let Ok(raw) = std::fs::read_to_string(&self.path) else {
            return (Workspace::empty(), Settings::default());
        };
        let Ok(state) = serde_json::from_str::<PersistedWorkspace>(&raw) else {
            return (Workspace::empty(), Settings::default());
        };
        let settings = Settings::from(&state.settings);
        (Workspace::from(state), settings)
    }

    pub fn save(&self, workspace: &Workspace, settings: &Settings) -> anyhow::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let state = PersistedWorkspace::from_workspace(workspace, settings);
        let bytes = serde_json::to_vec_pretty(&state)?;
        let temp = self.path.with_extension("json.tmp");
        std::fs::write(&temp, bytes)?;
        std::fs::rename(temp, &self.path)?;
        Ok(())
    }
}

impl PersistedWorkspace {
    fn from_workspace(workspace: &Workspace, settings: &Settings) -> Self {
        Self {
            bots: workspace.bots.iter().map(PersistedBot::from).collect(),
            chats: workspace.chats.iter().map(PersistedChat::from).collect(),
            tokens_used: workspace.tokens_used,
            tokens_cap: workspace.tokens_cap,
            settings: PersistedSettings::from(settings),
            queue: workspace.queue.clone(),
        }
    }
}

impl From<&Settings> for PersistedSettings {
    fn from(settings: &Settings) -> Self {
        Self {
            mode: match settings.mode {
                Mode::Simple => PersistedMode::Simple,
                Mode::Advanced => PersistedMode::Advanced,
            },
            appearance: settings.appearance.map(|appearance| match appearance {
                AppearancePreference::Dark => PersistedAppearance::Dark,
                AppearancePreference::Light => PersistedAppearance::Light,
            }),
            disabled_runtimes: settings.disabled_runtimes.clone(),
            default_runtime: settings.default_runtime.clone(),
            send_on_enter: settings.send_on_enter,
        }
    }
}

impl From<&PersistedSettings> for Settings {
    fn from(value: &PersistedSettings) -> Self {
        Self {
            mode: match value.mode {
                PersistedMode::Simple => Mode::Simple,
                PersistedMode::Advanced => Mode::Advanced,
            },
            appearance: value.appearance.map(|appearance| match appearance {
                PersistedAppearance::Dark => AppearancePreference::Dark,
                PersistedAppearance::Light => AppearancePreference::Light,
            }),
            disabled_runtimes: value.disabled_runtimes.clone(),
            default_runtime: value.default_runtime.clone(),
            send_on_enter: value.send_on_enter,
        }
    }
}

impl From<PersistedWorkspace> for Workspace {
    fn from(value: PersistedWorkspace) -> Self {
        let bots = value
            .bots
            .into_iter()
            .map(|bot| Bot {
                id: bot.id,
                pinned: bot.pinned,
                name: bot.name.into(),
                role: bot.role.into(),
                color: bot.color,
                mascot: mascot(&bot.mascot),
                setup_status: match bot.setup_status {
                    PersistedBotSetupStatus::WelcomePending => BotSetupStatus::WelcomePending,
                    PersistedBotSetupStatus::InterviewInProgress => BotSetupStatus::Retryable,
                    PersistedBotSetupStatus::Complete => BotSetupStatus::Complete,
                    PersistedBotSetupStatus::Deferred => BotSetupStatus::Deferred,
                    PersistedBotSetupStatus::Retryable => BotSetupStatus::Retryable,
                },
                runtime: bot.runtime.into(),
                presence: Presence::Resting,
                activity: "Ready".into(),
                folder: bot.folder.into(),
                folder_grants: if bot.folder_grants.is_empty() {
                    // Legacy folders never recorded separate rights; migrate
                    // conservatively rather than preserving implicit writes.
                    bot.allowed_folders
                        .iter()
                        .cloned()
                        .map(FolderGrant::read_only)
                        .collect()
                } else {
                    bot.folder_grants
                },
                allowed_folders: bot.allowed_folders,
                skills: bot.skills,
                composio_connectors: bot.composio_connectors,
                personality: bot.personality.into(),
                response_style: bot.response_style.into(),
                working_method: bot.working_method.into(),
                instructions: bot.instructions.into(),
                tokens: bot.tokens,
                context_limit: bot.context_limit,
                sandbox: bot.sandbox,
            })
            .collect();
        let chats = value.chats.into_iter().map(Chat::from).collect::<Vec<_>>();
        let selected = chats.len().saturating_sub(1);
        Self {
            bots,
            chats,
            selected,
            tokens_used: value.tokens_used,
            tokens_cap: value.tokens_cap,
            queue: value.queue,
        }
    }
}

impl From<&Bot> for PersistedBot {
    fn from(bot: &Bot) -> Self {
        Self {
            id: bot.id,
            pinned: bot.pinned,
            name: bot.name.to_string(),
            role: bot.role.to_string(),
            color: bot.color,
            mascot: bot.mascot.id_str().to_string(),
            setup_status: match bot.setup_status {
                BotSetupStatus::WelcomePending => PersistedBotSetupStatus::WelcomePending,
                BotSetupStatus::InterviewInProgress => PersistedBotSetupStatus::InterviewInProgress,
                BotSetupStatus::Complete => PersistedBotSetupStatus::Complete,
                BotSetupStatus::Deferred => PersistedBotSetupStatus::Deferred,
                BotSetupStatus::Retryable => PersistedBotSetupStatus::Retryable,
            },
            runtime: bot.runtime.to_string(),
            folder: bot.folder.to_string(),
            allowed_folders: bot
                .folder_grants
                .iter()
                .filter(|grant| grant.write)
                .map(|grant| grant.path.clone())
                .collect(),
            folder_grants: bot.folder_grants.clone(),
            skills: bot.skills.clone(),
            composio_connectors: bot.composio_connectors.clone(),
            personality: bot.personality.to_string(),
            response_style: bot.response_style.to_string(),
            working_method: bot.working_method.to_string(),
            instructions: bot.instructions.to_string(),
            tokens: bot.tokens,
            context_limit: bot.context_limit,
            sandbox: bot.sandbox,
        }
    }
}

impl From<&Chat> for PersistedChat {
    fn from(chat: &Chat) -> Self {
        Self {
            id: chat.id,
            pinned: chat.pinned,
            title: chat.title.to_string(),
            bot: chat.bot,
            members: chat.members.clone(),
            messages: chat.messages.iter().map(PersistedMessage::from).collect(),
            preview: chat.preview.to_string(),
            time: chat.time.to_string(),
            session_id: chat.session_id.clone(),
        }
    }
}

impl From<PersistedChat> for Chat {
    fn from(chat: PersistedChat) -> Self {
        let mut messages: Vec<Message> = chat.messages.into_iter().map(Message::from).collect();
        // A run is never persisted as live: an empty trailing bot message is
        // the placeholder left by a crash. Mark it instead of showing a
        // forever-empty reply.
        if let Some(last) = messages.last_mut()
            && last.author == Author::Bot
            && last.parts.is_empty()
        {
            last.parts
                .push(Part::Text("Interrupted by restart.".to_string()));
            last.stopped = true;
        }
        Self {
            id: chat.id,
            pinned: chat.pinned,
            title: chat.title.into(),
            bot: chat.bot,
            members: chat.members,
            messages,
            preview: chat.preview.into(),
            time: chat.time.into(),
            session_id: chat.session_id,
        }
    }
}

impl From<&Message> for PersistedMessage {
    fn from(message: &Message) -> Self {
        let author = match message.author {
            Author::You => "you",
            Author::Bot => "bot",
            Author::System => "system",
        };
        Self {
            author: author.to_string(),
            bot: message.bot,
            text: message
                .parts
                .iter()
                .map(|part| match part {
                    Part::Text(text) => text.as_str(),
                    Part::Attachment { path } => path.as_str(),
                    Part::Thought { text, .. } => text.as_str(),
                    Part::Tool { label, .. } => label.as_str(),
                    Part::Files { path, .. } => path.as_str(),
                    Part::Note { text, .. } => text.as_str(),
                    Part::Approval { title, .. } => title.as_str(),
                    Part::SetupChoice { resolved } | Part::SetupApproval { resolved } => {
                        resolved.as_deref().unwrap_or("")
                    }
                    Part::SetupQuestion { question, .. } | Part::Question { question, .. } => {
                        question.as_str()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"),
            parts: Some(message.parts.iter().map(PersistedPart::from).collect()),
            time: message.time.to_string(),
            duration_ms: message.duration_ms,
            activity_expanded: message.activity_expanded,
            stopped: message.stopped,
            steered: message.steered,
        }
    }
}

impl From<&Part> for PersistedPart {
    fn from(part: &Part) -> Self {
        match part {
            Part::Text(text) => Self::Text { text: text.clone() },
            Part::SetupChoice { resolved } => Self::SetupChoice {
                resolved: resolved.clone(),
            },
            Part::SetupApproval { resolved } => Self::SetupApproval {
                resolved: resolved.clone(),
            },
            Part::SetupQuestion { question, answer } => Self::SetupQuestion {
                question: question.clone(),
                answer: answer.clone(),
            },
            Part::Attachment { path } => Self::Attachment { path: path.clone() },
            Part::Thought { text, collapsed } => Self::Thought {
                text: text.clone(),
                collapsed: *collapsed,
            },
            Part::Tool {
                icon,
                label,
                detail,
                done,
                failed,
                result,
                duration_ms,
                ..
            } => Self::Tool {
                icon: icon.to_string(),
                label: label.clone(),
                detail: detail.clone(),
                done: *done,
                failed: *failed,
                result: result.clone(),
                duration_ms: *duration_ms,
            },
            Part::Files {
                path,
                added,
                removed,
                old_text,
                new_text,
                diff_expanded,
                undo_error,
                undone,
            } => Self::Files {
                path: path.clone(),
                added: *added,
                removed: *removed,
                old_text: old_text.clone(),
                new_text: new_text.clone(),
                diff_expanded: *diff_expanded,
                undo_error: undo_error.clone(),
                undone: *undone,
            },
            Part::Note { text, undone } => Self::Note {
                text: text.clone(),
                undone: *undone,
            },
            Part::Approval {
                kicker,
                title,
                detail,
                request,
                choices,
                grant_folder_choice,
                resolved,
            } => Self::Approval {
                kicker: kicker.clone(),
                title: title.clone(),
                detail: detail.clone(),
                request: *request,
                choices: choices
                    .iter()
                    .map(|(label, choice)| {
                        (
                            label.clone(),
                            PersistedApprovalChoice::Exact(choice.clone()),
                        )
                    })
                    .collect(),
                grant_folder_choice: *grant_folder_choice,
                resolved: resolved.clone(),
            },
            Part::Question {
                request,
                index,
                header,
                question,
                options,
                multi_select,
                allow_free_text,
                secret,
                selected,
                resolved,
            } => Self::Question {
                request: *request,
                index: *index,
                header: header.clone(),
                question: question.clone(),
                options: options.clone(),
                multi_select: *multi_select,
                allow_free_text: *allow_free_text,
                secret: *secret,
                selected: selected.clone(),
                resolved: resolved.clone(),
            },
        }
    }
}

impl From<PersistedPart> for Part {
    fn from(part: PersistedPart) -> Self {
        match part {
            PersistedPart::Text { text } => Self::Text(text),
            PersistedPart::SetupChoice { resolved } => Self::SetupChoice { resolved },
            PersistedPart::SetupApproval { resolved } => Self::SetupApproval { resolved },
            PersistedPart::SetupQuestion { question, answer } => {
                Self::SetupQuestion { question, answer }
            }
            PersistedPart::Attachment { path } => Self::Attachment { path },
            PersistedPart::Thought { text, collapsed } => Self::Thought { text, collapsed },
            PersistedPart::Tool {
                icon,
                label,
                detail,
                done,
                failed,
                result,
                duration_ms,
            } => Self::Tool {
                icon: icon_id(&icon),
                label,
                detail,
                done,
                failed,
                result,
                duration_ms,
                started_at: None,
            },
            PersistedPart::Files {
                path,
                added,
                removed,
                old_text,
                new_text,
                diff_expanded,
                undo_error,
                undone,
            } => Self::Files {
                path,
                added,
                removed,
                old_text,
                new_text,
                diff_expanded,
                undo_error,
                undone,
            },
            PersistedPart::Note { text, undone } => Self::Note { text, undone },
            PersistedPart::Approval {
                kicker,
                title,
                detail,
                request,
                choices,
                grant_folder_choice,
                resolved,
            } => {
                let choices = choices
                    .into_iter()
                    .map(|(label, choice)| {
                        let choice = match choice {
                            PersistedApprovalChoice::Legacy(true) => PermissionChoice::Allow,
                            PersistedApprovalChoice::Legacy(false) => PermissionChoice::Deny,
                            PersistedApprovalChoice::Exact(choice) => choice,
                        };
                        (label, choice)
                    })
                    .collect();
                Self::Approval {
                    kicker,
                    title,
                    detail,
                    request,
                    choices,
                    grant_folder_choice,
                    resolved,
                }
            }
            PersistedPart::Question {
                request,
                index,
                header,
                question,
                options,
                multi_select,
                allow_free_text,
                secret,
                selected,
                resolved,
            } => Self::Question {
                request,
                index,
                header,
                question,
                options,
                multi_select,
                allow_free_text,
                secret,
                selected,
                resolved,
            },
        }
    }
}

/// Map a persisted icon name back to one of the bundled glyph ids. Unknown
/// names fall back to the generic bot glyph rather than failing the load.
fn icon_id(name: &str) -> &'static str {
    match name {
        "terminal" => "terminal",
        "file" => "file",
        "search" => "search",
        "globe" => "globe",
        _ => "bot",
    }
}

impl From<PersistedMessage> for Message {
    fn from(message: PersistedMessage) -> Self {
        let author = match message.author.as_str() {
            "you" => Author::You,
            "system" => Author::System,
            _ => Author::Bot,
        };
        let parts = match message.parts {
            Some(parts) => parts.into_iter().map(Part::from).collect(),
            None if message.text.is_empty() => Vec::new(),
            None => vec![Part::Text(message.text)],
        };
        Self {
            author,
            bot: message.bot,
            parts,
            time: message.time.into(),
            streaming: false,
            duration_ms: message.duration_ms,
            started_at: None,
            activity_expanded: message.activity_expanded,
            stopped: message.stopped,
            steered: message.steered,
        }
    }
}

/// Mascot ids written before the geometric set. They still load, each
/// folded onto one of the current shapes so old bots keep a stable identity.
const LEGACY_MASCOTS: [&str; 26] = [
    "arch", "bean", "blob", "capsule", "cloud", "clover", "crystal", "cylinder", "dome", "egg",
    "flower", "gem", "heart", "hex", "house", "leaf", "pebble", "pumpkin", "shield", "sparkle",
    "square", "squircle", "star", "tablet", "teardrop", "wedge",
];

fn mascot(id: &str) -> MascotShape {
    if let Some(shape) = MascotShape::ALL
        .into_iter()
        .find(|shape| shape.id_str() == id)
    {
        return shape;
    }
    LEGACY_MASCOTS
        .iter()
        .position(|legacy| *legacy == id)
        .map(MascotShape::from_index)
        .unwrap_or_default()
}

pub fn expand_home(path: &str) -> PathBuf {
    if path == "~" {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(path).to_path_buf());
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(rest))
            .unwrap_or_else(|| PathBuf::from(path));
    }
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace_with_parts(parts: Vec<Part>) -> Workspace {
        let mut workspace = Workspace::empty();
        workspace.bots.push(Bot {
            id: 1,
            pinned: false,
            name: "Scout".into(),
            role: "Research".into(),
            color: 0,
            mascot: MascotShape::Circle,
            setup_status: BotSetupStatus::Complete,
            runtime: "codex".into(),
            presence: Presence::Resting,
            activity: "Ready".into(),
            folder: "/tmp".into(),
            allowed_folders: Vec::new(),
            folder_grants: Vec::new(),
            skills: Vec::new(),
            composio_connectors: Vec::new(),
            personality: String::new().into(),
            response_style: String::new().into(),
            working_method: String::new().into(),
            instructions: String::new().into(),
            tokens: 0,
            context_limit: None,
            sandbox: SandboxLevel::DangerFullAccess,
        });
        workspace.chats.push(Chat {
            id: 1,
            pinned: false,
            title: "Chat".into(),
            bot: Some(1),
            members: Vec::new(),
            messages: vec![Message {
                author: Author::Bot,
                bot: Some(1),
                parts,
                time: "now".into(),
                streaming: false,
                duration_ms: None,
                started_at: None,
                activity_expanded: false,
                stopped: false,
                steered: false,
            }],
            preview: "preview".into(),
            time: "now".into(),
            session_id: Some("sess-1".into()),
        });
        workspace.selected = 0;
        workspace
    }

    #[test]
    fn composio_toolkit_permissions_round_trip_without_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let mut workspace = workspace_with_parts(Vec::new());
        workspace.bots[0].composio_connectors = vec!["gmail".into(), "google_calendar".into()];
        storage.save(&workspace, &Settings::default()).unwrap();
        let (loaded, _) = storage.load();
        assert_eq!(
            loaded.bots[0].composio_connectors,
            ["gmail", "google_calendar"]
        );
        let persisted = std::fs::read_to_string(storage.path).unwrap();
        assert!(persisted.contains("google_calendar"));
        assert!(!persisted.to_ascii_lowercase().contains("api_key"));
        assert!(!persisted.contains("platform-secret"));
    }

    #[test]
    fn legacy_bot_json_without_composio_assignment_defaults_to_empty() {
        let raw = serde_json::json!({
            "id": 1, "name": "Scout", "role": "Research", "color": 0,
            "mascot": "circle", "runtime": "codex", "folder": "/tmp",
            "instructions": "", "tokens": 0
        });
        let bot: PersistedBot = serde_json::from_value(raw).unwrap();
        assert!(bot.composio_connectors.is_empty());
    }

    #[test]
    fn empty_trailing_bot_reply_is_marked_interrupted_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let workspace = workspace_with_parts(Vec::new());
        storage.save(&workspace, &Settings::default()).unwrap();
        let (loaded, _) = storage.load();
        let last = loaded.chats[0].messages.last().unwrap();
        assert!(last.stopped);
        assert_eq!(last.text(), "Interrupted by restart.");
    }

    #[test]
    fn queued_turns_survive_a_restart_in_order_with_their_pause_state() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let mut workspace = workspace_with_parts(Vec::new());
        workspace.queue = vec![
            QueuedRun {
                id: 1,
                bot: 1,
                chat: 1,
                prompt: "first".into(),
                text: "first".into(),
                attachments: Vec::new(),
                paused: false,
                created_at: "now".into(),
            },
            QueuedRun {
                id: 2,
                bot: 1,
                chat: 1,
                prompt: "second".into(),
                text: "second".into(),
                attachments: vec!["/tmp/note.txt".into()],
                paused: true,
                created_at: "now".into(),
            },
        ];
        storage.save(&workspace, &Settings::default()).unwrap();
        let (loaded, _) = storage.load();
        assert_eq!(loaded.queue, workspace.queue);
        assert_eq!(loaded.queue[0].id, 1);
        assert!(loaded.queue[1].paused);
    }

    #[test]
    fn steering_marker_survives_storage_and_old_files_default_to_false() {
        let mut message = workspace_with_parts(vec![Part::Text("hi".into())])
            .chats
            .remove(0)
            .messages
            .remove(0);
        message.steered = true;
        let persisted = PersistedMessage::from(&message);
        let back = Message::from(persisted);
        assert!(back.steered);

        let old = r#"{
            "author": "you",
            "text": "hi",
            "time": "now",
            "stopped": false
        }"#;
        let decoded: PersistedMessage = serde_json::from_str(old).unwrap();
        assert!(!decoded.steered);
    }

    fn all_parts() -> Vec<Part> {
        vec![
            Part::Text("hello".to_string()),
            Part::Thought {
                text: "thinking".to_string(),
                collapsed: true,
            },
            Part::Tool {
                icon: "terminal",
                label: "cargo test".to_string(),
                detail: Some("workspace".to_string()),
                done: true,
                failed: false,
                result: Some("ok".to_string()),
                duration_ms: Some(1500),
                started_at: None,
            },
            Part::Files {
                path: "src/main.rs".to_string(),
                added: 10,
                removed: 2,
                old_text: None,
                new_text: None,
                diff_expanded: false,
                undo_error: None,
                undone: false,
            },
            Part::Note {
                text: "renamed file".to_string(),
                undone: true,
            },
            Part::Approval {
                kicker: "Autorisation".to_string(),
                title: "Exécuter une commande".to_string(),
                detail: "cargo publish".to_string(),
                request: Some(42),
                choices: vec![
                    ("Autoriser une fois".to_string(), PermissionChoice::Allow),
                    ("Refuser".to_string(), PermissionChoice::Deny),
                ],
                grant_folder_choice: None,
                resolved: Some("Autorisé".to_string()),
            },
            Part::Question {
                request: 7,
                index: 0,
                header: "Deploy".to_string(),
                question: "Which env?".to_string(),
                options: vec!["staging".to_string(), "prod".to_string()],
                multi_select: false,
                allow_free_text: true,
                secret: false,
                selected: vec!["staging".to_string()],
                resolved: Some("staging".to_string()),
            },
        ]
    }

    #[test]
    fn rich_parts_survive_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let mut workspace = workspace_with_parts(all_parts());
        let bot = workspace.bot_mut(1).unwrap();
        bot.skills = vec!["web-research".into(), "summarize".into()];
        bot.personality = "Curious and rigorous".into();
        bot.response_style = "Concise and structured".into();
        bot.working_method = "Verify sources".into();
        let expected = format!("{:?}", workspace.chats[0].messages[0].parts);

        storage.save(&workspace, &Settings::default()).unwrap();
        let (loaded, _) = storage.load();

        assert_eq!(loaded.bots[0].personality.as_ref(), "Curious and rigorous");
        assert_eq!(
            loaded.bots[0].response_style.as_ref(),
            "Concise and structured"
        );
        assert_eq!(loaded.bots[0].working_method.as_ref(), "Verify sources");
        assert_eq!(loaded.bots[0].skills, ["web-research", "summarize"]);
        assert_eq!(format!("{:?}", loaded.chats[0].messages[0].parts), expected);
        assert_eq!(loaded.chats[0].session_id.as_deref(), Some("sess-1"));
    }

    #[test]
    fn legacy_bot_defaults_to_completed_setup_without_prompting_again() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        std::fs::write(
            storage.path.clone(),
            r#"{"bots":[{"id":1,"name":"Old","role":"Research","color":0,"mascot":"circle","runtime":"codex","folder":"/tmp/private","instructions":"","tokens":0}],"chats":[],"tokens_used":0,"tokens_cap":100}"#,
        ).unwrap();

        let (workspace, _) = storage.load();

        assert_eq!(
            workspace.bots[0].setup_status,
            crate::domain::model::BotSetupStatus::Complete
        );
        assert!(workspace.bots[0].skills.is_empty());
    }

    #[test]
    fn onboarding_state_and_choice_survive_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let mut workspace = workspace_with_parts(vec![Part::SetupChoice { resolved: None }]);
        workspace.bots[0].setup_status = crate::domain::model::BotSetupStatus::WelcomePending;

        storage.save(&workspace, &Settings::default()).unwrap();
        let (loaded, _) = storage.load();

        assert_eq!(
            loaded.bots[0].setup_status,
            crate::domain::model::BotSetupStatus::WelcomePending
        );
        assert!(matches!(
            loaded.chats[0].messages[0].parts[0],
            Part::SetupChoice { resolved: None }
        ));
    }

    #[test]
    fn tool_failure_survives_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let workspace = workspace_with_parts(vec![Part::Tool {
            icon: "terminal",
            label: "cargo test".to_string(),
            detail: None,
            done: true,
            failed: true,
            result: Some("Run failed".to_string()),
            duration_ms: None,
            started_at: None,
        }]);

        storage.save(&workspace, &Settings::default()).unwrap();
        let (loaded, _) = storage.load();

        match &loaded.chats[0].messages[0].parts[0] {
            Part::Tool {
                done,
                failed,
                result,
                ..
            } => {
                assert!(*done);
                assert!(*failed);
                assert_eq!(result.as_deref(), Some("Run failed"));
            }
            other => panic!("expected a tool part, got {other:?}"),
        }
    }

    #[test]
    fn legacy_tool_part_without_failed_loads_as_success() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        std::fs::create_dir_all(dir.path()).unwrap();
        std::fs::write(
            storage.path.clone(),
            r#"{
                "bots": [],
                "chats": [{
                    "id": 1,
                    "title": "Old",
                    "bot": null,
                    "members": [],
                    "messages": [{
                        "author": "bot",
                        "bot": null,
                        "text": "cargo test",
                        "parts": [{
                            "kind": "tool",
                            "icon": "terminal",
                            "label": "cargo test",
                            "detail": null,
                            "done": true,
                            "result": "ok"
                        }],
                        "time": "yesterday",
                        "stopped": false
                    }],
                    "preview": "cargo test",
                    "time": "yesterday"
                }],
                "tokens_used": 0,
                "tokens_cap": 100
            }"#,
        )
        .unwrap();

        let (loaded, _) = storage.load();

        match &loaded.chats[0].messages[0].parts[0] {
            Part::Tool { done, failed, .. } => {
                assert!(*done);
                assert!(!*failed);
            }
            other => panic!("expected a tool part, got {other:?}"),
        }
    }

    #[test]
    fn settings_survive_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let settings = Settings {
            mode: Mode::Advanced,
            appearance: Some(crate::domain::model::AppearancePreference::Dark),
            disabled_runtimes: Vec::new(),
            default_runtime: "grok".to_string(),
            send_on_enter: false,
        };

        storage.save(&Workspace::empty(), &settings).unwrap();
        let (_, loaded) = storage.load();

        assert_eq!(loaded.mode, Mode::Advanced);
        assert_eq!(loaded.default_runtime, "grok");
        assert!(!loaded.send_on_enter);
    }

    #[test]
    fn legacy_folder_grants_migrate_to_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        std::fs::write(
            storage.path.clone(),
            r#"{"bots":[{"id":1,"name":"Old","role":"Research","color":0,"mascot":"circle","runtime":"codex","folder":"/tmp/private","allowed_folders":["/tmp/shared"],"instructions":"","tokens":0}],"chats":[],"tokens_used":0,"tokens_cap":100}"#,
        ).unwrap();
        let (workspace, _) = storage.load();
        let grant = &workspace.bots[0].folder_grants[0];
        assert_eq!(grant.path, "/tmp/shared");
        assert!(grant.read);
        assert!(!grant.write);
    }

    #[test]
    fn legacy_file_without_settings_loads_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        std::fs::create_dir_all(dir.path()).unwrap();
        std::fs::write(
            storage.path.clone(),
            r#"{"bots": [], "chats": [], "tokens_used": 0, "tokens_cap": 100}"#,
        )
        .unwrap();

        let (_, settings) = storage.load();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn unknown_tool_icon_falls_back_to_bot() {
        assert_eq!(icon_id("terminal"), "terminal");
        assert_eq!(icon_id("made-up"), "bot");
    }

    #[test]
    fn setup_question_persistence_round_trips_question_and_answer() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        let mut workspace = Workspace::empty();
        workspace.chats.push(Chat {
            id: 1,
            pinned: false,
            title: "Setup".into(),
            bot: Some(1),
            members: vec![1],
            messages: vec![Message {
                author: Author::Bot,
                bot: Some(1),
                parts: vec![Part::SetupQuestion {
                    question: "What tone should I use?".into(),
                    answer: Some("Warm and concise".into()),
                }],
                time: "now".into(),
                streaming: false,
                duration_ms: None,
                started_at: None,
                activity_expanded: false,
                stopped: false,
                steered: false,
            }],
            preview: "What tone should I use?".into(),
            time: "now".into(),
            session_id: None,
        });

        storage.save(&workspace, &Settings::default()).unwrap();
        let (loaded, _) = storage.load();
        assert!(matches!(
            &loaded.chats[0].messages[0].parts[0],
            Part::SetupQuestion { question, answer: Some(answer) }
                if question == "What tone should I use?" && answer == "Warm and concise"
        ));
    }

    #[test]
    fn setup_question_persistence_preserves_legacy_messages_without_parts() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        std::fs::write(
            storage.path.clone(),
            r#"{"bots": [], "chats": [{"id": 1, "title": "Old", "bot": null, "members": [], "messages": [{"author": "bot", "bot": null, "text": "legacy line", "time": "yesterday", "stopped": false}], "preview": "legacy line", "time": "yesterday"}], "tokens_used": 0, "tokens_cap": 100}"#,
        ).unwrap();
        let (workspace, _) = storage.load();
        assert!(matches!(
            &workspace.chats[0].messages[0].parts[0],
            Part::Text(text) if text == "legacy line"
        ));
    }

    #[test]
    fn legacy_text_only_message_loads_as_single_text_part() {
        let dir = tempfile::tempdir().unwrap();
        let storage = AppStorage::new(dir.path());
        std::fs::create_dir_all(dir.path()).unwrap();
        std::fs::write(
            storage.path.clone(),
            r#"{
                "bots": [],
                "chats": [{
                    "id": 1,
                    "title": "Old",
                    "bot": null,
                    "members": [],
                    "messages": [{
                        "author": "bot",
                        "bot": null,
                        "text": "legacy line",
                        "time": "yesterday",
                        "stopped": false
                    }],
                    "preview": "legacy line",
                    "time": "yesterday"
                }],
                "tokens_used": 0,
                "tokens_cap": 100
            }"#,
        )
        .unwrap();

        let (workspace, _) = storage.load();
        let parts = &workspace.chats[0].messages[0].parts;
        assert_eq!(parts.len(), 1);
        assert!(matches!(parts[0], Part::Text(ref text) if text == "legacy line"));
    }

    #[test]
    fn empty_legacy_message_loads_without_parts() {
        let message = PersistedMessage {
            author: "you".to_string(),
            bot: None,
            text: String::new(),
            parts: None,
            time: "now".to_string(),
            duration_ms: None,
            activity_expanded: false,
            stopped: false,
            steered: false,
        };
        let message = Message::from(message);
        assert!(message.parts.is_empty());
        assert_eq!(message.author, Author::You);
    }

    #[test]
    fn octelis_migrates_aucteris_state_without_deleting_it() {
        let base = std::env::temp_dir().join(format!("octelis-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let legacy = base.join("aucteris");
        std::fs::create_dir_all(legacy.join("bot-workspaces/1")).unwrap();
        std::fs::write(legacy.join("desktop-state.json"), "{\"bots\":[]}").unwrap();
        std::fs::write(legacy.join("bot-workspaces/1/notes.md"), "notes").unwrap();
        let target = base.join("octelis");

        migrate_legacy_data_dir(&base, &target);

        assert_eq!(
            std::fs::read_to_string(target.join("desktop-state.json")).unwrap(),
            "{\"bots\":[]}"
        );
        assert_eq!(
            std::fs::read_to_string(target.join("bot-workspaces/1/notes.md")).unwrap(),
            "notes"
        );
        assert!(
            legacy.join("desktop-state.json").exists(),
            "legacy Aucteris data must remain readable"
        );

        // A second launch never overwrites state Octelis already owns.
        std::fs::write(target.join("desktop-state.json"), "{}").unwrap();
        migrate_legacy_data_dir(&base, &target);
        assert_eq!(
            std::fs::read_to_string(target.join("desktop-state.json")).unwrap(),
            "{}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn migration_is_a_noop_without_legacy_data() {
        let base = std::env::temp_dir().join(format!("octelis-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let target = base.join("octelis");
        migrate_legacy_data_dir(&base, &target);
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
