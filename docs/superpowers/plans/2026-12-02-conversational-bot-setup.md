# Conversational Bot Setup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create bots with only a name and role, then specialize them through a Yes/No onboarding conversation in their transcript, with their selected runtime conducting the interview and Aucteris validating and saving the resulting profile.

**Architecture:** Aucteris owns onboarding state, transcript choice controls, runtime prompt mode, validation and profile persistence. The existing runtime question protocol presents interview questions; a strict, bounded profile payload is extracted from the completed onboarding response and only then applied. No profile content grants tools, connectors, skills, or permissions, and no shared runtime configuration is changed.

**Tech Stack:** Rust 2024, GPUI, serde, existing Aucteris engine and `aucteris-harness` question protocol.

**Spec:** `docs/superpowers/specs/2026-12-02-conversational-bot-setup-design.md`

## Global Constraints

- Name and role are the only required fields at bot creation; use the app's selected default runtime and existing generated identity defaults.
- “Not now” does not launch a runtime; Aucteris keeps/applies safe default instructions adapted to the bot role.
- “Continue setup” uses the runtime already selected for that bot to conduct the interview in the transcript.
- Aucteris, not the runtime, validates and persists only `personality`, `response_style`, `working_method`, and `instructions` from a bounded structured result.
- Profile content never grants tools, skills, connectors, or filesystem permissions.
- Do not alter global/shared runtime configuration; preserve old saved workspace compatibility and all pre-existing local changes.
- Follow `.cargo/config.toml` build-job cap; run focused Rust checks and tests.

## Review Focus

- Repeated activation or stale/double-click of Yes does not start duplicate onboarding runs — Task 2 test.
- Missing, malformed, oversized, or extra-field profile payload leaves the saved profile unchanged — Task 3 tests.
- Ordinary conversation output that resembles setup metadata cannot mutate a bot profile — Task 3 test.
- Legacy bot/chat saves without onboarding fields load without an onboarding run or data loss — Task 1 persistence test.
- Runtime missing/failing during onboarding leaves profile usable and gives a clear retry path — Task 2 integration-level test.

---

## File and Module Responsibilities

- `apps/desktop/src/presentation/ui/dialog{.rs,/bot_form.rs,/lifecycle.rs}`: creation requires only name and role; edit mode retains full profile controls.
- `apps/desktop/src/domain/model.rs`: onboarding status and transcript's local Yes/No choice part.
- `apps/desktop/src/infrastructure/storage.rs`: backward-compatible persistence for bot onboarding status and the choice part.
- `apps/desktop/src/presentation/ui/chat/cards.rs`, `presentation/ui/action.rs`, `presentation/ui/shell/actions.rs`: render and resolve local onboarding choices.
- `apps/desktop/src/presentation/ui/shell/run.rs`: start setup only after affirmative choice; distinguish setup run from ordinary run and finalize status.
- `apps/desktop/src/application/engine.rs`: setup prompt mode and strict payload parser/validator, separate from normal user prompts.
- Desktop unit tests in owning modules: defaults, persistence, reducer/choice behavior, payload parsing and save gating.

## Task 1: Minimal Bot Creation and Persisted Onboarding State

**Files:**
- Modify: `apps/desktop/src/presentation/ui/dialog/bot_form.rs`
- Modify: `apps/desktop/src/presentation/ui/dialog/lifecycle.rs`
- Modify: `apps/desktop/src/domain/model.rs`
- Modify: `apps/desktop/src/infrastructure/storage.rs`
- Tests: `apps/desktop/src/presentation/ui/dialog.rs`, `apps/desktop/src/infrastructure/storage.rs`

**Interfaces:**
- New bots submit name and role with advanced fields empty; existing bots still edit all profile fields.
- Add `BotSetupStatus` with serialized states sufficient to distinguish welcome pending, interview in progress, complete, and deferred/retryable; old bots default to complete so existing users are not unexpectedly prompted.
- Add a transcript-local onboarding choice part with resolved state and two fixed options; absent for old messages.

- [ ] **Step 1: Add failing tests** for creation omitting advanced inputs while edit keeps them, legacy bot status default, and persistence round-trip of setup status and choice resolution.
- [ ] **Step 2: Run focused tests** and confirm failures are caused by missing behavior.
- [ ] **Step 3: Implement** minimal create defaults and backward-compatible serialized onboarding state/choice representation.
- [ ] **Step 4: Run** `cargo test -p aucteris-desktop` and `cargo fmt --all --check`.

## Task 2: Transcript Welcome, Yes/No Choice, and Runtime Interview Lifecycle

**Files:**
- Modify: `apps/desktop/src/presentation/ui/shell/actions.rs`
- Modify: `apps/desktop/src/presentation/ui/action.rs`
- Modify: `apps/desktop/src/presentation/ui/chat/cards.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs`
- Modify: `apps/desktop/src/presentation/ui/shell.rs`
- Tests: relevant domain/action/run tests in desktop crate

**Interfaces:**
- Creating a bot adds a bot welcome message with one unresolved local choice in its newly selected transcript.
- Choosing “Not now” resolves the choice, applies role-based default instructions without launching the runtime, and marks setup deferred/retryable.
- Choosing “Continue setup” resolves the choice and starts exactly one onboarding run using the bot's stored runtime; the run uses no prior session id on first setup and is visibly tied to that bot chat.
- Setup state becomes interview-in-progress before spawn; runtime unavailable/start failure returns it to a retryable state and adds a transcript explanation.
- Ordinary submissions and ordinary runtime questions keep existing behavior.

- [ ] **Step 1: Add failing tests** for welcome choice creation, deferred choice not launching a run and applying role defaults, affirmative choice launching only once, and failed runtime restoring retryable state.
- [ ] **Step 2: Run focused tests** and observe the expected missing behavior.
- [ ] **Step 3: Implement** the local choice card/action and isolated onboarding run lifecycle using the existing transcript and harness question flow.
- [ ] **Step 4: Run** `cargo test -p aucteris-desktop` and `cargo check -p aucteris-desktop`.

## Task 3: Strict Result Validation and Aucteris-Owned Profile Save

**Files:**
- Modify: `apps/desktop/src/application/engine.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs`
- Modify: `apps/desktop/src/domain/model.rs` only if a focused profile result type belongs there
- Tests: `apps/desktop/src/application/engine.rs` and run lifecycle module

**Interfaces:**
- Add a distinct setup prompt composer that asks the selected runtime to conduct a conversational role-focused interview, then include a delimited JSON object with exactly the four approved string profile fields and a human-readable summary.
- Add a pure parser/validator with a fixed marker, required four fields, no unknown keys, non-empty bounded total payload and bounded individual field lengths. Invalid output returns an error and changes no profile data.
- On successful completion of a setup run, apply only validated fields to the bot in Aucteris, mark setup complete, and keep the readable summary in the transcript without exposing the machine payload as user-facing content.
- Setup run result handling is separate from ordinary run completion; ordinary assistant responses can never update profile state.
- On invalid/missing result, keep the current profile, mark setup retryable, preserve transcript content needed to explain the issue and offer retry.

- [ ] **Step 1: Add failing tests** for exact valid payload parsing, absent/malformed/oversized/extra-key rejection, ordinary-run non-mutation, and valid setup result save.
- [ ] **Step 2: Run focused tests** and verify expected failures.
- [ ] **Step 3: Implement** setup prompt, strict parser, bounded validation and Aucteris-only completion save.
- [ ] **Step 4: Run** focused application/run tests and `cargo test -p aucteris-desktop`.

## Task 4: Full Verification and Flow Review

**Files:** all task files above; no unrelated cleanup.

- [ ] **Step 1: Verify** name/role-only creation, welcome choice, deferred path, runtime-led question path, structured profile save and overview editing.
- [ ] **Step 2: Verify** old workspace fixtures load without onboarding prompts; missing runtime and invalid result are recoverable.
- [ ] **Step 3: Run** `cargo fmt --all --check`, `cargo test -p aucteris-desktop`, `cargo test -p aucteris-harness`, `cargo test -p aucteris-capabilities`, `cargo check -p aucteris-desktop`, and `git diff --check`.
- [ ] **Step 4: Inspect changed paths and ensure no shared runtime configuration or unrelated local work was modified.**
