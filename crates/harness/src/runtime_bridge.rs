//! Temporary adapter from the pinned Komet drivers to the local Backend
//! contract.
//!
//! This is the only harness module allowed to import the source runtime while
//! drivers are migrated (Task 4); it disappears with them.

use crate::backend::{
    Backend, BackendEvent, EventStream, Model, RunControls, ToolDiff, UserInputAnswer,
    UserInputQuestion,
};
use crate::protocol::{AdapterError, DoneStatus, RunPhase, SessionRequest, TodoItem, ToolCall};
use async_trait::async_trait;
use aucteris_runtime::{
    AcpHarness, ClaudeHarness, CodexHarness, Harness, RequestInputFn, RequestPermissionFn,
};
use aucteris_runtime_proto as kp;
use futures::StreamExt;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

/// Resolve a runtime id to a Komet driver, wrapped in the local contract.
pub fn driver(runtime: &str) -> Option<Arc<dyn Backend>> {
    driver_harness(runtime).map(wrap)
}

/// The raw Komet driver behind a runtime id. Mission execution still goes
/// through the source trait until the drivers are ported (Task 4).
pub fn driver_harness(runtime: &str) -> Option<Arc<dyn Harness>> {
    match runtime.split(':').next().unwrap_or(runtime) {
        "claude-code" => Some(Arc::new(ClaudeHarness::new())),
        "codex" => Some(Arc::new(CodexHarness::new())),
        "opencode" => Some(Arc::new(AcpHarness::opencode())),
        "devin" => Some(Arc::new(AcpHarness::devin())),
        "grok" => Some(Arc::new(AcpHarness::grok())),
        "cline" => Some(Arc::new(AcpHarness::cline())),
        "copilot" => Some(Arc::new(AcpHarness::copilot())),
        "hermes" => Some(Arc::new(AcpHarness::hermes())),
        _ => None,
    }
}

/// Expose any Komet harness (a driver or the CLI fallback) as a local backend.
pub fn wrap(inner: Arc<dyn Harness>) -> Arc<dyn Backend> {
    Arc::new(KometBackend { inner })
}

struct KometBackend {
    inner: Arc<dyn Harness>,
}

#[async_trait]
impl Backend for KometBackend {
    fn supports_steering(&self) -> bool {
        self.inner.supports_steering()
    }

    async fn models(&self) -> Result<Vec<Model>, AdapterError> {
        self.inner
            .models()
            .await
            .map(|models| models.into_iter().map(Into::into).collect())
            .map_err(adapter_error)
    }

    async fn run(
        &self,
        request: SessionRequest,
        controls: RunControls,
    ) -> Result<EventStream, AdapterError> {
        let request = request
            .into_runtime()
            .map_err(|error| AdapterError::Protocol {
                message: error.to_string(),
            })?;
        let RunControls {
            request_input,
            request_permission,
            steering,
            interrupt,
            env,
        } = controls;

        // Local steer mailbox -> the driver's own mailbox.
        let (steer_tx, steer_rx) = mpsc::channel(64);
        tokio::spawn(async move {
            let mut steering = steering;
            while let Some(message) = steering.recv().await {
                let forwarded = steer_tx
                    .send(aucteris_runtime::SteerMessage {
                        prompt: message.prompt,
                        message_id: message.message_id,
                    })
                    .await;
                if forwarded.is_err() {
                    break;
                }
            }
        });

        // Questions: the driver asks in its own types, the host answers locally.
        let request_input: RequestInputFn = Box::new(move |questions, _source| {
            let (tx, rx) = oneshot::channel();
            let local_rx = request_input(questions.into_iter().map(Into::into).collect());
            tokio::spawn(async move {
                if let Ok(answers) = local_rx.await {
                    let _ = tx.send(answers.into_iter().map(Into::into).collect());
                }
            });
            rx
        });

        // Permissions: same crossing, both directions.
        let request_permission: RequestPermissionFn =
            Box::new(move |kind, summary, choices, tool_call_id| {
                let (tx, rx) = oneshot::channel();
                let local_rx = request_permission(
                    kind.into(),
                    summary,
                    choices.into_iter().map(Into::into).collect(),
                    tool_call_id,
                );
                tokio::spawn(async move {
                    if let Ok(choice) = local_rx.await {
                        let _ = tx.send(choice.into());
                    }
                });
                rx
            });

        let controls = aucteris_runtime::RunControls {
            request_input,
            request_permission,
            steering: steer_rx,
            interrupt,
            env,
        };
        let stream = self
            .inner
            .run(request, controls)
            .await
            .map_err(adapter_error)?;
        Ok(stream
            .filter_map(|item| async move {
                match item {
                    Ok(event) => local_event(event).map(Ok),
                    Err(error) => Some(Err(adapter_error(error))),
                }
            })
            .boxed())
    }
}

fn adapter_error(error: aucteris_runtime::HarnessError) -> AdapterError {
    use aucteris_runtime::HarnessError as Source;
    match error {
        Source::NotInstalled(message) | Source::Install(message) => AdapterError::Spawn { message },
        Source::Protocol(message) => AdapterError::Protocol { message },
        Source::Io(error) => AdapterError::Io {
            message: error.to_string(),
        },
    }
}

fn local_event(event: kp::AgentEvent) -> Option<BackendEvent> {
    Some(match event {
        kp::AgentEvent::SessionStarted {
            model, session_id, ..
        } => BackendEvent::SessionStarted { model, session_id },
        kp::AgentEvent::TextDelta { text } => BackendEvent::TextDelta { text },
        kp::AgentEvent::ReasoningDelta { text } => BackendEvent::ReasoningDelta { text },
        kp::AgentEvent::ToolCall { call, .. } => BackendEvent::ToolCall { call: call.into() },
        kp::AgentEvent::ToolResult {
            is_error,
            output,
            diff,
            ..
        } => BackendEvent::ToolResult {
            is_error,
            output,
            diff: diff.map(Into::into),
        },
        kp::AgentEvent::ToolProgress { text, append, .. } => {
            BackendEvent::ToolProgress { text, append }
        }
        kp::AgentEvent::RunPhase { phase } => BackendEvent::RunPhase {
            phase: phase.into(),
        },
        kp::AgentEvent::Usage {
            input_tokens,
            output_tokens,
            context_limit,
            ..
        } => BackendEvent::Usage {
            input: input_tokens,
            output: output_tokens,
            context_limit,
        },
        kp::AgentEvent::ContextWindow { stats } if stats.context_limit > 0 => {
            BackendEvent::ContextWindow {
                limit: stats.context_limit,
            }
        }
        kp::AgentEvent::ContextCompaction { status, .. } => BackendEvent::Compaction {
            status: format!("{status:?}"),
        },
        kp::AgentEvent::Error { message, .. } => BackendEvent::Error { message },
        kp::AgentEvent::Done {
            status,
            error,
            session_id,
            result,
            ..
        } => BackendEvent::Done {
            status: status.into(),
            error,
            session_id,
            result,
        },
        _ => return None,
    })
}

impl From<kp::Model> for Model {
    fn from(model: kp::Model) -> Self {
        Self {
            id: model.id,
            label: model.label,
            description: model.description,
        }
    }
}

impl From<kp::UserInputQuestion> for UserInputQuestion {
    fn from(question: kp::UserInputQuestion) -> Self {
        Self {
            id: question.id,
            header: question.header,
            question: question.question,
            options: question.options,
            multi_select: question.multi_select,
            option_descriptions: question.option_descriptions,
            allow_free_text: question.allow_free_text,
            secret: question.secret,
            default: question.default,
        }
    }
}

impl From<UserInputAnswer> for kp::UserInputAnswer {
    fn from(answer: UserInputAnswer) -> Self {
        Self {
            question_id: answer.question_id,
            labels: answer.labels,
            free_text: answer.free_text,
        }
    }
}

impl From<kp::ToolDiff> for ToolDiff {
    fn from(diff: kp::ToolDiff) -> Self {
        Self {
            path: diff.path,
            old_text: diff.old_text,
            new_text: diff.new_text,
        }
    }
}

impl From<kp::ToolCall> for ToolCall {
    fn from(call: kp::ToolCall) -> Self {
        match call {
            kp::ToolCall::Exec { command } => Self::Exec { command },
            kp::ToolCall::ReadFile { path } => Self::ReadFile { path },
            kp::ToolCall::WriteFile { path, content } => Self::WriteFile { path, content },
            kp::ToolCall::EditFile {
                path,
                old_string,
                new_string,
            } => Self::EditFile {
                path,
                old_string,
                new_string,
            },
            kp::ToolCall::ApplyPatch { path } => Self::ApplyPatch { path },
            kp::ToolCall::Search { pattern, path } => Self::Search { pattern, path },
            kp::ToolCall::Glob { pattern } => Self::Glob { pattern },
            kp::ToolCall::WebFetch { url, prompt } => Self::WebFetch { url, prompt },
            kp::ToolCall::WebSearch { query } => Self::WebSearch { query },
            kp::ToolCall::Todo { items } => Self::Todo {
                items: items
                    .into_iter()
                    .map(|item| TodoItem {
                        text: item.text,
                        done: item.done,
                    })
                    .collect(),
            },
            kp::ToolCall::Mcp {
                server,
                tool,
                input,
            } => Self::Mcp {
                server,
                tool,
                input,
            },
            kp::ToolCall::Unknown { name, input } => Self::Unknown { name, input },
        }
    }
}

impl From<kp::DoneStatus> for DoneStatus {
    fn from(status: kp::DoneStatus) -> Self {
        match status {
            kp::DoneStatus::Completed => Self::Completed,
            kp::DoneStatus::Interrupted => Self::Interrupted,
            kp::DoneStatus::Errored => Self::Errored,
        }
    }
}

impl From<kp::RunPhase> for RunPhase {
    fn from(phase: kp::RunPhase) -> Self {
        match phase {
            kp::RunPhase::Starting => Self::Starting,
            kp::RunPhase::WaitingModel => Self::WaitingModel,
            kp::RunPhase::Streaming => Self::Streaming,
            kp::RunPhase::Tool => Self::Tool,
        }
    }
}
