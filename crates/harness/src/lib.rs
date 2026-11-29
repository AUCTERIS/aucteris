//! Aucteris harness layer — local protocol contracts plus the existing
//! runtime/session implementations while drivers are migrated in later tasks.
//!
//! Desktop consumers use [`protocol`] and must not depend on a Komet crate.
//! The session and mission internals temporarily retain the source runtime
//! crates until their dedicated port tasks are complete.

pub mod backend;
pub mod protocol;

pub use aucteris_runtime;
pub use backend::{
    Backend, BackendEvent, EventStream, Model, RunControls, SteerMessage, ToolDiff,
    UserInputAnswer, UserInputQuestion,
};
pub use protocol::{
    AdapterError, DoneStatus, PermissionChoice, PermissionDecision, PermissionKind,
    PermissionRequest, RunPhase, RuntimeCapabilities, RuntimeEvent, SandboxLevel, SandboxOptions,
    Scope, SessionIdentity, SessionRequest, ToolCall, ToolEvent, WorktreeSpec,
};

pub mod cli_backend;
pub mod mission;
#[doc(hidden)]
pub mod runtime_bridge;
pub mod session;
