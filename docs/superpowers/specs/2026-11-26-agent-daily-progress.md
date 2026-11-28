# Agent daily roadmap — progress

Date: 2026-11-26. Branch `feat/octelis-runtime-independent`.

This records what actually landed from the ten-item roadmap, and what is
still missing. It is deliberately narrower than the brief: no item is
marked done on the strength of a UI placeholder.

## Landed

| # | Item | State |
|---|------|-------|
| 1 | Per-bot FIFO queue | Done. Turns sent while another run is live go into `Workspace.queue`; the oldest non-paused turn of any bot starts when a run finishes. Pause, resume and cancel live in the bot panel. A `Running` marker and the panel's `Run actif` line name the chat that owns the live run. The queue is persisted in `desktop-state.json`, restored on launch and the oldest runnable turn resumes automatically. A trailing empty bot reply (crash artifact) is marked `Interrupted by restart.` on load. |
| 2 | Attachments | Done. The real file picker stores absolute paths in the draft; attachments are shown in the transcript, persisted, and passed through `SessionRequest.attachments` after canonicalisation (missing files dropped, duplicates removed). |
| 5 | More ACP harnesses | Partial. Cline, GitHub Copilot and Hermes are in the desktop catalog and have native Komet drivers, so they appear in the provider picker when installed. Cursor needs the Node shim; Kimi and Mistral have no driver in the vendored runtime and were not invented. |
| 9 | Steering UX | Done. A steered user message keeps a `Steered` marker through storage; a turn that cannot steer is queued with an explicit system note instead of silently doing nothing. |
| 10 | Branching | Done. `Brancher` on any user or bot message copies the conversation up to that message into a new chat. The branch starts without the source session id, so it cannot resume turns it does not contain. |

## Partial or blocked

### 3 — context compaction

The runtime's `ContextCompaction` event is now carried through the harness
and shown in the run status (`Compacting context…`, `Context compacted`, …).
The context gauge already used `context_usage()` / `ContextWindow`.

Automatic compaction *before* saturation is not implemented. There is no
generic compact command in the harness protocol; only ACP advertises a
session-local `compact` command, and sending it as a prompt would be a
different operation. Faking a summariser would be worse than the gap.

### 4 — memories

Every chat run now offers the `aucteris-memory` MCP server on the external
slot when the binary is resolvable (`AUCTERIS_MEMORY_BIN` or PATH), with an
isolated `memory/` directory under the app data dir. Missing binary simply
disables memory; it never fails a run.

Blocked on the environment: no `aucteris-memory` binary exists in this
workspace or on PATH, and the memory review UI needs a storage format the
server owns. Injection is wired; review and the server itself are not.

### 6 — custom endpoints / local servers

Not started. Selecting an Ollama or LM Studio endpoint would require an
OpenAI-compatible agent backend (streaming, tool calls, approvals). The
app has no such backend, so a picker entry would be a fake control.

### 7 — model catalog with capabilities and limits

Partially pre-existing: a static `SUPPORTED_MODELS` list feeds the provider
picker. It carries labels and badges, not context limits or capability
flags, and live discovery does not report them either.

### 8 — external themes

Not started. Themes are compiled Rust palettes; there is no theme file
format, watcher or reload path. Adding a hot-reloaded format is a design
task of its own, not a file-drop.

## Verification

- `cargo test -p aucteris-desktop`: 46 passed.
- `cargo test -p aucteris-harness`: 13 unit + 4 protocol tests passed.
- New tests cover attachment canonicalisation, steering persistence, queue
  persistence and order, crash marker, and branch prefix/session reset.

## Suggested next order

1. Ship or vendor `aucteris-memory`, then add the review surface.
2. Decide the auto-compaction contract with the runtime (a real command,
   not a synthesised prompt).
3. Only then endpoints, catalog limits and external themes.
