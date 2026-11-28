//! Octelis-owned session backend contract.
//!
//! One [`Backend`] per runtime drives a chat run: it starts the runtime with a
//! local [`SessionRequest`], streams [`BackendEvent`]s and declares what the
//! adapter can do (steering, resume, approvals). Desktop and session code
//! depend on this contract, never on a source runtime crate.
//!
//! While the current drivers are still the pinned Komet implementations,
//! [`crate::runtime_bridge`] adapts them to this trait. That bridge is deleted
//! once the native drivers land.

use crate::protocol::{
    AdapterError, DoneStatus, PermissionChoice, PermissionKind, RunPhase, RuntimeCapabilities,
    SessionRequest, ToolCall,
};
use async_trait::async_trait;
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

/// Stream of events produced by one run. Errors end the run.
pub type EventStream = BoxStream<'static, Result<BackendEvent, AdapterError>>;

/// A model advertised by a runtime's own CLI.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A question the agent is blocked on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInputQuestion {
    pub id: String,
    #[serde(default)]
    pub header: String,
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub multi_select: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub option_descriptions: Vec<String>,
    #[serde(default)]
    pub allow_free_text: bool,
    #[serde(default)]
    pub secret: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

/// One answered question, handed back to the agent once the set is complete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInputAnswer {
    pub question_id: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_text: Option<String>,
}

/// Old and new text of a file a tool wrote: enough for a chip's line counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDiff {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_text: Option<String>,
    pub new_text: String,
}

/// Everything a run reports to the session layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BackendEvent {
    SessionStarted {
        model: String,
        session_id: String,
    },
    TextDelta {
        text: String,
    },
    ReasoningDelta {
        text: String,
    },
    ToolCall {
        call: ToolCall,
    },
    ToolResult {
        is_error: bool,
        output: Option<String>,
        diff: Option<ToolDiff>,
    },
    ToolProgress {
        text: String,
        append: bool,
    },
    RunPhase {
        phase: RunPhase,
    },
    Usage {
        input: u64,
        output: u64,
        context_limit: Option<u64>,
    },
    ContextWindow {
        limit: u64,
    },
    /// The runtime is compacting (or finished compacting) its own context.
    Compaction {
        status: String,
    },
    Error {
        message: String,
    },
    Done {
        status: DoneStatus,
        error: Option<String>,
        session_id: Option<String>,
        /// The agent's final assertion, when it produced one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<String>,
    },
}

/// A steer prompt pushed into a live run; delivered at the adapter's boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteerMessage {
    pub prompt: String,
    pub message_id: Option<String>,
}

/// Asks the user questions and awaits the answers (blocks the agent).
pub type RequestInputFn =
    Box<dyn Fn(Vec<UserInputQuestion>) -> oneshot::Receiver<Vec<UserInputAnswer>> + Send + Sync>;

/// Asks the user to approve an action; a dropped receiver degrades to Deny.
pub type RequestPermissionFn = Box<
    dyn Fn(
            PermissionKind,
            String,
            Vec<PermissionChoice>,
            Option<String>,
        ) -> oneshot::Receiver<PermissionChoice>
        + Send
        + Sync,
>;

/// Host-side controls handed to a run.
pub struct RunControls {
    pub request_input: RequestInputFn,
    pub request_permission: RequestPermissionFn,
    /// Steer prompts consumed at the adapter's steering boundary. The adapter
    /// must hold this receiver for the whole run: dropping it closes steering
    /// while the session still reports the run as steerable.
    pub steering: mpsc::Receiver<SteerMessage>,
    /// Cancel to interrupt the run.
    pub interrupt: CancellationToken,
    /// Per-run child environment additions; never serialized or logged.
    pub env: Vec<(String, String)>,
}

impl RunControls {
    pub fn noop_permission() -> RequestPermissionFn {
        Box::new(|_kind, _summary, _choices, _tool_call_id| {
            let (tx, rx) = oneshot::channel();
            let _ = tx.send(PermissionChoice::Deny);
            rx
        })
    }
}

/// A runtime the session layer can start, stream and steer.
#[async_trait]
pub trait Backend: Send + Sync {
    /// Whether live steer prompts reach this adapter mid-run.
    fn supports_steering(&self) -> bool {
        false
    }

    /// What this adapter can do, for UI gating. Adapters override the parts
    /// their CLI genuinely supports.
    fn capabilities(&self) -> RuntimeCapabilities {
        RuntimeCapabilities {
            interrupt: true,
            steering: self.supports_steering(),
            ..RuntimeCapabilities::default()
        }
    }

    /// Models the runtime accepts. Blocking callers run this off the UI thread.
    async fn models(&self) -> Result<Vec<Model>, AdapterError>;

    /// Start one run; the returned stream ends with a [`BackendEvent::Done`]
    /// or an error.
    async fn run(
        &self,
        request: SessionRequest,
        controls: RunControls,
    ) -> Result<EventStream, AdapterError>;
}
