//! Octelis-owned runtime protocol and shared contracts.
//!
//! Provenance: protocol shapes and serde spellings were characterized against
//! Komet 1.3.7 (`komet-proto`, pinned source revision `5f7320d`) and the MIT
//! Comet fork. This module defines local contracts rather than re-exporting
//! that crate. The narrow `SessionRequest` bridge below exists only while the
//! existing session/driver implementation is migrated in later tasks.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxLevel {
    #[default]
    ReadOnly,
    WorkspaceWrite,
    DangerFullAccess,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Chat,
    Repo,
    Pattern(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PermissionChoice {
    #[default]
    Allow,
    AllowAlways {
        scope: Scope,
    },
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PermissionKind {
    Tool { name: String },
    Command { cmdline: String },
    FileWrite { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRequest {
    pub request_id: String,
    pub kind: PermissionKind,
    pub summary: String,
    pub choices: Vec<PermissionChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionDecision {
    pub request_id: String,
    pub choice: PermissionChoice,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToolCall {
    Exec {
        command: String,
    },
    ReadFile {
        path: String,
    },
    WriteFile {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<String>,
    },
    EditFile {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_string: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new_string: Option<String>,
    },
    ApplyPatch {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
    Search {
        pattern: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
    Glob {
        pattern: String,
    },
    WebFetch {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
    },
    WebSearch {
        query: String,
    },
    Todo {
        #[serde(default)]
        items: Vec<TodoItem>,
    },
    Mcp {
        server: String,
        tool: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input: Option<serde_json::Value>,
    },
    Unknown {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input: Option<serde_json::Value>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToolEvent {
    Call {
        id: String,
        call: ToolCall,
    },
    Result {
        id: String,
        is_error: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<String>,
    },
    Progress {
        id: String,
        text: String,
        #[serde(default)]
        append: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunPhase {
    Starting,
    WaitingModel,
    Streaming,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DoneStatus {
    Completed,
    Interrupted,
    Errored,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionIdentity {
    pub runtime: String,
    pub session_id: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeCapabilities {
    #[serde(default)]
    pub resume: bool,
    #[serde(default)]
    pub interrupt: bool,
    #[serde(default)]
    pub steering: bool,
    #[serde(default)]
    pub permissions: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AdapterError {
    Spawn { message: String },
    Protocol { message: String },
    Io { message: String },
    Unsupported { capability: String },
    Interrupted,
}

impl std::fmt::Display for AdapterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn { message } | Self::Protocol { message } | Self::Io { message } => {
                f.write_str(message)
            }
            Self::Unsupported { capability } => write!(f, "unsupported capability: {capability}"),
            Self::Interrupted => f.write_str("runtime interrupted"),
        }
    }
}

impl std::error::Error for AdapterError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RuntimeEvent {
    SessionStarted {
        harness: String,
        model: String,
        #[serde(default)]
        tools: Vec<String>,
        cwd: String,
        session_id: String,
        assistant_message_id: String,
    },
    RunPhase {
        phase: RunPhase,
    },
    TextDelta {
        text: String,
    },
    ReasoningDelta {
        text: String,
    },
    ToolCall {
        id: String,
        call: ToolCall,
    },
    ToolResult {
        id: String,
        is_error: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<String>,
    },
    ToolProgress {
        id: String,
        text: String,
        #[serde(default)]
        append: bool,
    },
    PermissionRequested {
        request_id: String,
        kind: PermissionKind,
        summary: String,
        choices: Vec<PermissionChoice>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool_call_id: Option<String>,
    },
    PermissionResolved {
        request_id: String,
        choice: PermissionChoice,
    },
    Error {
        message: String,
    },
    Done {
        status: DoneStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_id: Option<String>,
    },
    Tool {
        event: ToolEvent,
    },
}

/// Request passed from the desktop application into the session boundary.
/// Its JSON fields retain the Aucteris desktop request spellings; runtime
/// implementation-only fields are kept here until the session port lands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRequest {
    pub prompt: String,
    #[serde(default)]
    pub runtime: String,
    #[serde(default)]
    pub harness: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub reasoning: Option<String>,
    #[serde(default)]
    pub model_options: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub sandbox: SandboxLevel,
    #[serde(default)]
    pub sandbox_options: Option<SandboxOptions>,
    #[serde(default)]
    pub auto_approve: bool,
    #[serde(default)]
    pub resume: Option<String>,
    #[serde(default)]
    pub attachments: Vec<String>,
    #[serde(default)]
    pub worktree: Option<WorktreeSpec>,
    #[serde(default)]
    pub permission_timeout_ms: Option<u64>,
    #[serde(default)]
    pub use_mcp: bool,
    #[serde(default)]
    pub mcp: Option<serde_json::Value>,
    #[serde(default)]
    pub mcp_external: Vec<serde_json::Value>,
    #[serde(default)]
    pub allowed_folders: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeSpec {
    pub repo_path: String,
    pub base: String,
}

/// Provider-native sandbox settings. The JSON payload is opaque at the
/// Aucteris protocol boundary and is validated by the selected runtime adapter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SandboxOptions(serde_json::Value);

impl SandboxOptions {
    pub fn from_level(level: SandboxLevel) -> Self {
        let source_level = match level {
            SandboxLevel::ReadOnly => aucteris_runtime_proto::SandboxLevel::ReadOnly,
            SandboxLevel::WorkspaceWrite => aucteris_runtime_proto::SandboxLevel::WorkspaceWrite,
            SandboxLevel::DangerFullAccess => {
                aucteris_runtime_proto::SandboxLevel::DangerFullAccess
            }
        };
        let value = serde_json::to_value(aucteris_runtime_proto::SandboxOptions::from_level(
            source_level,
        ))
        .expect("sandbox options serialize");
        Self(value)
    }

    pub fn set_claude_additional_directories(&mut self, directories: Vec<String>) {
        self.set_claude_field("additionalDirectories", directories);
    }

    /// Deny runtime tools during a read-only setup interview.
    pub fn set_claude_disallowed_tools(&mut self, tools: Vec<String>) {
        self.set_claude_field("disallowedTools", tools);
    }

    fn set_claude_field(&mut self, key: &str, value: impl serde::Serialize) {
        if !self
            .0
            .get("claude")
            .is_some_and(serde_json::Value::is_object)
        {
            self.0["claude"] = serde_json::json!({});
        }
        self.0["claude"][key] = serde_json::to_value(value).expect("sandbox field serializes");
    }

    pub fn into_runtime(self) -> Result<aucteris_runtime_proto::SandboxOptions, serde_json::Error> {
        serde_json::from_value(serde_json::to_value(self)?)
    }
}

impl SessionRequest {
    /// Convert at the private session/driver seam while those implementations
    /// still use the source protocol. Public desktop modules use only this
    /// local request type.
    pub fn into_runtime(self) -> Result<aucteris_runtime_proto::RunRequest, serde_json::Error> {
        let mut value = serde_json::to_value(self)?;
        let object = value
            .as_object_mut()
            .expect("serialized session request is an object");
        object.remove("runtime");
        object.remove("allowedFolders");
        if let Some(harness) = object.get("harness").and_then(serde_json::Value::as_str) {
            let harness = aucteris_runtime_proto::HarnessId::from_slug(harness);
            if let Some(harness) = harness {
                object.insert("harness".into(), serde_json::to_value(harness)?);
            } else {
                object.remove("harness");
            }
        }
        if let Some(reasoning) = object.get("reasoning").and_then(serde_json::Value::as_str) {
            let reasoning = aucteris_runtime_proto::ReasoningLevel::from_thinking_id(reasoning);
            if let Some(reasoning) = reasoning {
                object.insert("reasoning".into(), serde_json::to_value(reasoning)?);
            } else {
                object.remove("reasoning");
            }
        }
        if let Some(options) = object.get("sandboxOptions").cloned()
            && !options.is_null()
        {
            object.insert(
                "sandboxOptions".into(),
                serde_json::to_value(
                    serde_json::from_value::<SandboxOptions>(options)?.into_runtime()?,
                )?,
            );
        }
        serde_json::from_value(value)
    }
}

impl From<PermissionChoice> for aucteris_runtime_proto::PermissionChoice {
    fn from(value: PermissionChoice) -> Self {
        match value {
            PermissionChoice::Allow => Self::Allow,
            PermissionChoice::AllowAlways { scope } => Self::AllowAlways {
                scope: match scope {
                    Scope::Chat => aucteris_runtime_proto::Scope::Chat,
                    Scope::Repo => aucteris_runtime_proto::Scope::Repo,
                    Scope::Pattern(pattern) => aucteris_runtime_proto::Scope::Pattern(pattern),
                },
            },
            PermissionChoice::Deny => Self::Deny,
        }
    }
}

impl From<aucteris_runtime_proto::PermissionChoice> for PermissionChoice {
    fn from(value: aucteris_runtime_proto::PermissionChoice) -> Self {
        match value {
            aucteris_runtime_proto::PermissionChoice::Allow => Self::Allow,
            aucteris_runtime_proto::PermissionChoice::AllowAlways { scope } => Self::AllowAlways {
                scope: match scope {
                    aucteris_runtime_proto::Scope::Chat => Scope::Chat,
                    aucteris_runtime_proto::Scope::Repo => Scope::Repo,
                    aucteris_runtime_proto::Scope::Pattern(pattern) => Scope::Pattern(pattern),
                },
            },
            aucteris_runtime_proto::PermissionChoice::Deny => Self::Deny,
        }
    }
}

impl From<aucteris_runtime_proto::PermissionKind> for PermissionKind {
    fn from(value: aucteris_runtime_proto::PermissionKind) -> Self {
        match value {
            aucteris_runtime_proto::PermissionKind::Tool { name } => Self::Tool { name },
            aucteris_runtime_proto::PermissionKind::Command { cmdline } => {
                Self::Command { cmdline }
            }
            aucteris_runtime_proto::PermissionKind::FileWrite { path } => Self::FileWrite { path },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_options_keep_the_source_runtime_wire_shape() {
        let mut options = SandboxOptions::from_level(SandboxLevel::WorkspaceWrite);
        options.set_claude_additional_directories(vec!["/workspace/shared".into()]);
        let value = serde_json::to_value(options).unwrap();
        assert_eq!(
            value["claude"]["additionalDirectories"][0],
            "/workspace/shared"
        );
        let decoded: aucteris_runtime_proto::SandboxOptions =
            serde_json::from_value(value).expect("local settings remain driver compatible");
        assert_eq!(
            decoded.claude.unwrap().additional_directories,
            ["/workspace/shared"]
        );
    }

    #[test]
    fn setup_interview_disallowed_tools_reach_the_runtime_driver() {
        let mut options = SandboxOptions::from_level(SandboxLevel::ReadOnly);
        options.set_claude_disallowed_tools(vec!["Bash(*)".into(), "Write(*)".into()]);
        let decoded: aucteris_runtime_proto::SandboxOptions =
            serde_json::from_value(serde_json::to_value(options).unwrap()).unwrap();
        assert_eq!(
            decoded.claude.unwrap().disallowed_tools,
            ["Bash(*)", "Write(*)"]
        );
    }

    #[test]
    fn session_request_bridge_preserves_runtime_request_fields() {
        let local = SessionRequest {
            prompt: "hello".into(),
            runtime: "claude-code".into(),
            cwd: "/workspace".into(),
            sandbox: SandboxLevel::WorkspaceWrite,
            sandbox_options: Some(SandboxOptions::from_level(SandboxLevel::WorkspaceWrite)),
            attachments: vec!["/workspace/note.txt".into()],
            ..Default::default()
        };
        let bridged = local.into_runtime().unwrap();
        assert_eq!(bridged.prompt, "hello");
        assert_eq!(bridged.cwd, "/workspace");
        assert_eq!(
            bridged.sandbox,
            aucteris_runtime_proto::SandboxLevel::WorkspaceWrite
        );
        assert!(bridged.harness.is_none());
        assert_eq!(bridged.attachments, ["/workspace/note.txt"]);
    }
}
