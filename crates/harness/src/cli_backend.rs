//! CliBackend: a local Backend over a core RuntimeAdapter.
//!
//! Runtimes without a native driver (gemini, mock) still get a
//! session-shaped backend so chats and missions share one API. The
//! capabilities are honestly degraded: single-shot runs, no resume, no
//! steering, no per-tool approvals — the wrapped adapter's own sandbox
//! plan still applies (bubblewrap when available), exactly like the
//! legacy mission path did.
//!
//! shortcut: allow_network: true is required — the agent CLI must reach
//! its own API through the sandbox. Selective egress (the engine's
//! EgressProxy allowlist) is not wired on this path; upgrade when a
//! runtime needs network-denied chats.

use crate::backend::{Backend, BackendEvent, EventStream, Model, RunControls};
use crate::protocol::{AdapterError, DoneStatus, RunPhase, SessionRequest, ToolCall};
use async_trait::async_trait;
use aucteris_core::runtime::{RunRequest as CoreRunRequest, RuntimeAdapter, RuntimeEvent};
use aucteris_core::sandbox::SandboxPlan;
use futures::StreamExt;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::Duration;
use tokio::sync::mpsc;

/// Local Backend over a core RuntimeAdapter.
pub struct CliBackend {
    adapter: Arc<dyn RuntimeAdapter>,
    runtime: String,
    allowed_folders: Vec<PathBuf>,
}

impl CliBackend {
    pub fn new(
        adapter: Arc<dyn RuntimeAdapter>,
        runtime: impl Into<String>,
        allowed_folders: Vec<PathBuf>,
    ) -> Self {
        Self {
            adapter,
            runtime: runtime.into(),
            allowed_folders,
        }
    }
}

#[async_trait]
impl Backend for CliBackend {
    fn supports_steering(&self) -> bool {
        false
    }

    async fn models(&self) -> Result<Vec<Model>, AdapterError> {
        Err(AdapterError::Unsupported {
            capability: format!("{} exposes no live model discovery", self.runtime),
        })
    }

    async fn run(
        &self,
        request: SessionRequest,
        controls: RunControls,
    ) -> Result<EventStream, AdapterError> {
        let adapter = self.adapter.clone();
        let runtime = self.runtime.clone();
        let (tx, rx) = mpsc::channel::<Result<BackendEvent, AdapterError>>(256);

        let workspace = PathBuf::from(&request.cwd);
        let run_dir = std::env::temp_dir().join(format!(
            "aucteris-cli-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&run_dir);
        let events_path = run_dir.join("events.jsonl");
        let pid_file = run_dir.join("child.pid");

        // Interrupt → kill the supervised process tree via its pid file.
        // The file appears at spawn time; poll briefly so a cancel that
        // lands mid-spawn still reaches the child.
        let interrupted = Arc::new(AtomicBool::new(false));
        // Signals the interrupt watcher to exit when the run finishes —
        // without it one pending task leaks per chat run.
        let run_done = Arc::new(tokio::sync::Notify::new());
        {
            let flag = interrupted.clone();
            let pid_file = pid_file.clone();
            let token = controls.interrupt.clone();
            let done = run_done.clone();
            tokio::spawn(async move {
                tokio::select! {
                    _ = token.cancelled() => {}
                    _ = done.notified() => return,
                }
                flag.store(true, Ordering::SeqCst);
                for _ in 0..100 {
                    if let Ok(raw) = std::fs::read_to_string(&pid_file)
                        && let Ok(pid) = raw.trim().parse::<u32>()
                        && aucteris_core::infrastructure::process::pid_alive(pid)
                    {
                        aucteris_core::infrastructure::process::kill_process_tree(
                            pid,
                            libc::SIGKILL,
                        );
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            });
        }

        // The core adapter is synchronous: run it on the blocking pool.
        let mut mounts = adapter.sandbox_mounts();
        for folder in &self.allowed_folders {
            if !mounts.rw_dirs.contains(folder) {
                mounts.rw_dirs.push(folder.clone());
            }
        }
        let core_req = CoreRunRequest {
            workspace: workspace.clone(),
            prompt: request.prompt.clone(),
            events_path,
            max_turns: u32::MAX,
            pid_file: Some(pid_file),
            // Same engine sandbox the legacy mission path applied:
            // bubblewrap when available, honest degradation otherwise.
            sandbox: Some(SandboxPlan {
                workspace: workspace.clone(),
                mounts,
                allow_network: true,
            }),
            cgroup_name: None,
            egress_filter: None,
            mcp: None,
            resume_session: request.resume.clone(),
            interactions: None,
            steering: None,
            event_sink: Some(runtime_event_sink(tx.clone(), runtime.clone())),
        };

        let flag = interrupted.clone();
        tokio::task::spawn_blocking(move || {
            let _ = tx.blocking_send(Ok(BackendEvent::RunPhase {
                phase: RunPhase::Starting,
            }));
            let outcome = adapter.run(core_req);
            let status = if flag.load(Ordering::SeqCst) {
                DoneStatus::Interrupted
            } else {
                match &outcome {
                    Ok(o) if o.exit_code == 0 => DoneStatus::Completed,
                    _ => DoneStatus::Errored,
                }
            };
            match outcome {
                Ok(o) => {
                    if let Some((input, output)) = o.usage {
                        let _ = tx.blocking_send(Ok(BackendEvent::Usage {
                            input,
                            output,
                            context_limit: None,
                        }));
                    }
                    let _ = tx.blocking_send(Ok(BackendEvent::Done {
                        status,
                        error: (o.exit_code != 0 && status == DoneStatus::Errored)
                            .then(|| format!("runtime exited with code {}", o.exit_code)),
                        session_id: None,
                        result: o.agent_assertion.clone(),
                    }));
                }
                Err(e) => {
                    let message = format!("{e:#}");
                    let _ = tx.blocking_send(Ok(BackendEvent::Error {
                        message: message.clone(),
                    }));
                    let _ = tx.blocking_send(Ok(BackendEvent::Done {
                        status: DoneStatus::Errored,
                        error: Some(message),
                        session_id: None,
                        result: None,
                    }));
                }
            }
            run_done.notify_one();
        });

        let stream = futures::stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|item| (item, rx))
        });
        Ok(stream.boxed())
    }
}

/// Bridge core RuntimeEvents into synthesized BackendEvents. The wrapped
/// adapter has no session/approval/steer protocol, so those surfaces stay
/// empty — capabilities are reported honestly instead.
fn runtime_event_sink(
    tx: mpsc::Sender<Result<BackendEvent, AdapterError>>,
    _runtime: String,
) -> Arc<dyn Fn(RuntimeEvent) + Send + Sync> {
    let saw_text = Arc::new(AtomicBool::new(false));
    let tool_seq = Arc::new(AtomicU64::new(1));
    let last_tool = Arc::new(Mutex::new(String::new()));
    Arc::new(move |event| {
        let backend_events: Vec<BackendEvent> = match event {
            RuntimeEvent::SessionStarted { .. } => vec![],
            RuntimeEvent::AssistantMessage { text } => {
                saw_text.store(true, Ordering::SeqCst);
                vec![BackendEvent::TextDelta { text }]
            }
            RuntimeEvent::FinalResult { text } => {
                if saw_text.load(Ordering::SeqCst) || text.trim().is_empty() {
                    vec![]
                } else {
                    vec![BackendEvent::TextDelta { text }]
                }
            }
            RuntimeEvent::ToolCall { name } => {
                let id = format!("tool-{}", tool_seq.fetch_add(1, Ordering::SeqCst));
                *last_tool.lock().unwrap_or_else(|e| e.into_inner()) = id.clone();
                vec![BackendEvent::ToolCall {
                    call: ToolCall::Unknown { name, input: None },
                }]
            }
            RuntimeEvent::ToolResult { ok } => {
                let _id = last_tool.lock().unwrap_or_else(|e| e.into_inner()).clone();
                vec![BackendEvent::ToolResult {
                    is_error: !ok,
                    output: None,
                    diff: None,
                }]
            }
            RuntimeEvent::Usage {
                input_tokens,
                output_tokens,
            } => vec![BackendEvent::Usage {
                input: input_tokens,
                output: output_tokens,
                context_limit: None,
            }],
            RuntimeEvent::Error { message } => vec![BackendEvent::Error { message }],
            RuntimeEvent::Other => vec![],
        };
        for event in backend_events {
            let _ = tx.blocking_send(Ok(event));
        }
    })
}
