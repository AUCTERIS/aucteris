# Structured Bot Setup Questions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Render runtime-proposed setup interview questions as local transcript cards with persisted answers.

**Architecture:** The runtime emits a bounded fenced JSON proposal in its normal reply. Aucteris parses it only at run completion, replaces the marker with a local `SetupQuestion` part, and accepts a free-text answer through a local submit action that continues the existing interview session. Storage serializes the new part with defaults; existing question cards and profile approval remain unchanged.

**Tech Stack:** Rust, GPUI, serde/serde_json, existing desktop workspace storage and session harness.

**Spec:** `docs/superpowers/specs/2026-12-02-structured-bot-setup-questions-design.md`

## Global Constraints
- Keep setup question/answer state local to Aucteris; do not allow questions or answers to grant capabilities or permissions.
- Only Aucteris validates and persists the approved profile fields, after explicit approval.
- Do not parse arbitrary prose heuristically; only accept the dedicated structured marker.
- Preserve compatibility with older persisted workspaces using serde defaults.
- Preserve existing local changes and runtime configuration; do not modify global runtime settings.

## Review Focus
- Missing, malformed, extra-key, or oversized JSON must not create a card or update the profile — parser tests in Task 1.
- Repeated/multiple markers must not create duplicate actionable cards — parser test in Task 1.
- Answer is blank or whitespace-only — submit remains unavailable and the question remains pending — action/model test in Task 3.
- Already-answered card clicked again — must not submit another turn — action test in Task 3.
- Old saved messages without this part still load normally — persistence test in Task 2.

---

### Task 1: Parse structured setup question proposals

**Files:**
- Modify: `apps/desktop/src/application/engine.rs`
- Test: unit tests in `apps/desktop/src/application/engine.rs`

**Interfaces:**
- Produces: `BotSetupQuestion { question: String }` and `parse_bot_setup_question(text: &str) -> anyhow::Result<BotSetupQuestion>`.
- Marker: one fenced block labeled `aucteris-setup-question`, JSON object with exactly one string property `question`; maximum question length 4096 bytes. Other text may surround it. Multiple matching blocks are rejected.

- [x] **Step 1: Write failing parser tests** for a valid proposal with surrounding prose, no marker, malformed JSON, missing/extra/non-string properties, oversized question, and duplicate blocks.
- [x] **Step 2: Run** `cargo test -p aucteris-desktop setup_question_tests`; expect failure because parser/types do not yet exist.
- [x] **Step 3: Implement** the bounded parser and exact schema in `engine.rs`; use serde_json and reject duplicate blocks rather than choosing one.
- [x] **Step 4: Run** `cargo test -p aucteris-desktop setup_question_tests`; expect all focused tests to pass.

### Task 2: Add a local persisted setup question part

**Files:**
- Modify: `apps/desktop/src/domain/model.rs`
- Modify: `apps/desktop/src/infrastructure/storage.rs`
- Test: model/storage unit tests in those files

**Interfaces:**
- Produces: `Part::SetupQuestion { question: String, answer: Option<String> }`.
- Storage mirror stores `question` and `answer`; `answer` defaults to `None` when absent.

- [x] **Step 1: Write failing tests** that a pending setup question round-trips with its answer, and legacy workspace messages without this variant load unchanged.
- [x] **Step 2: Run** `cargo test -p aucteris-desktop setup_question_persistence`; expect the new variant/serialization to be missing.
- [x] **Step 3: Implement** the Part variant and persisted mirror/conversion; keep the variant local and independent from runtime question request IDs.
- [x] **Step 4: Run** `cargo test -p aucteris-desktop setup_question_persistence`; expect pass.

### Task 3: Render and answer setup question cards

**Files:**
- Modify: `apps/desktop/src/presentation/ui/chat/cards.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/actions.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs`
- Modify: `apps/desktop/src/presentation/ui/shell.rs` only if state needed
- Tests: focused unit tests alongside model/action code

**Interfaces:**
- Produces: local handler `answer_bot_setup_question(chat_index, message_index, part_index, answer, window, cx)`.
- Pending card has a Reply action that focuses the existing composer; the next non-empty submit is associated with that card, then sent via the selected bot's existing interview session. Resolved card is read-only and displays the answer. It does not call `answer_question` in the harness.

- [ ] **Step 1: Write failing state/guard tests** proving whitespace-only answer leaves the card unanswered, a resolved card cannot be answered twice, and a reply association is consumed only by a non-empty submit. (The domain guard test covers blank and duplicate answers; UI-level submit association remains untested.)
- [ ] **Step 2: Run** the focused setup card/action test; expect missing handler/state behavior. (No isolated UI action test exists yet.)
- [x] **Step 3: Implement** a card matching the existing setup-choice card visual style. Its Reply action marks that card as the pending composer target and focuses the existing composer; submitting a non-empty draft stores it on that card, starts the setup interview continuation, and clears the target. Prevent duplicate submission.
- [x] **Step 4: Run** focused tests and `cargo check -p aucteris-desktop`.

### Task 4: Convert proposals into cards and verify full behavior

**Files:**
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs`
- Modify: `apps/desktop/src/application/engine.rs` prompt text
- Tests: existing parser, storage, and desktop tests

**Interfaces:**
- On a setup-interview run completion, a valid question proposal is removed from displayed assistant text and appended as `Part::SetupQuestion { question, answer: None }` to that bot reply.
- Prompt instructs the runtime to ask one question at a time using the exact marker/schema and forbids profile JSON until profile-review/approval.

- [ ] **Step 1: Add a failing test** for conversion semantics: valid marker produces a local question part and leaves no visible raw marker; ordinary prose is unchanged and invalid profile data remains unapplied. (Parser extraction is unit-tested; end-to-end completion conversion is not.)
- [ ] **Step 2: Run** the focused conversion test; expect failure. (No isolated completion conversion test exists yet.)
- [x] **Step 3: Implement** completion handling that parses only setup interview replies, strips the dedicated marker on success, and adds the card. Keep profile parse/approval behavior intact.
- [x] **Step 4: Update prompt** with the exact structured question format; do not add runtime tool permissions.
- [x] **Step 5: Verify** `cargo fmt --all --check`, `cargo check -p aucteris-desktop`, `cargo test -p aucteris-desktop`, `cargo test -p aucteris-harness`, and `cargo test -p aucteris-capabilities`, then `git diff --check`.
