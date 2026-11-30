# Aucteris Bot Specialization and Capabilities Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let users create bots with only name, role and instructions, specialize them from the bot overview, and later manage skills and connectors as Aucteris-owned capabilities without altering global runtime configuration or requiring Komet at build/runtime for product-owned state.

**Architecture:** Aucteris owns bot profiles, plugin catalog/assignments, authorization decisions and per-session capability resolution. Aucteris runtime adapters translate only verified effective capabilities into isolated runtime inputs; the harness executes sessions and reports events. Existing Komet-derived runtime drivers may remain as execution implementation details during this scope, but capability/profile contracts must not depend on Komet types and plugins must not write to shared CLI configuration.

**Tech Stack:** Rust 2024 workspace, GPUI desktop, serde-based local storage, `aucteris-core`, current `aucteris-harness`, provider CLI adapters.

**Spec:** `docs/architecture/aucteris-owned-capabilities.md`

## Global Constraints

- Keep bot creation focused on name, role and instructions; advanced personality/style/method settings are optional and editing remains available from the overview.
- A bot profile influences prompts but never grants skills, connectors, tools, or filesystem permissions by itself.
- Aucteris owns plugin identities, bot assignments, grants and session-resolution policy; no plugin application code imports Komet contracts.
- Never alter global/shared configuration of Claude Code or another installed runtime to install or expose an Aucteris plugin.
- A capability is shown effective only after the selected adapter confirms it can be provided in isolation for that session; unknown is unavailable.
- Keep secrets out of bot profiles, prompts, history and logs; send only the minimum runtime-specific material needed.
- Preserve pre-existing working-tree changes and legacy user data; do not reset or clean the repository.
- Follow `.cargo/config.toml` build-job cap; use focused `cargo check/test -p` runs.
- Do not implement Composio, external MCP transport or actual plugin installation in the profile/UI tasks before the adapter isolation contract is proven.

## Review Focus

- Hidden advanced fields retain data and do not trap focus or break keyboard tab order — Task 1 tests and UI check.
- Old profile files deserialize with empty advanced values and keep current default instructions — Task 2 storage tests.
- A profile instruction cannot manufacture a plugin assignment or override runtime safety — Task 3 prompt and policy tests.
- Unassigned, disabled, unauthorized or unsupported plugin tools never enter an effective session plan — Task 4 resolver tests.
- Concurrent sessions and cleanup failures never write or leak into shared runtime configuration — Task 5 adapter isolation tests.
- Runtime/plugin status failures do not hide or corrupt locally saved Aucteris bot profiles — Task 6 persistence/UI tests.

---

## File and Module Responsibilities

- `apps/desktop/src/presentation/ui/dialog{.rs,/bot_form.rs,/lifecycle.rs}`: simple create form, optional advanced disclosure, keyboard and focus behavior.
- `apps/desktop/src/presentation/ui/bot_panel.rs`: overview-based profile and capability management.
- `apps/desktop/src/domain/model.rs`: bot profile and Aucteris domain references only; avoid provider protocol types.
- `apps/desktop/src/infrastructure/storage.rs`: local persistence and backward-compatible migrations/defaults.
- `apps/desktop/src/application/engine.rs`: profile prompt assembly, capability resolution, per-run handoff.
- `crates/capabilities/`: provider-neutral plugin manifests, assignments, permissions, effective plans and resolver; depends on standard library/serde only, not Komet or harness.
- `crates/harness/`: execution boundary. Add only neutral session input fields if required; do not put catalog, Composio, plugin ownership, or durable assignment storage here.
- Runtime adapter modules (selected after Task 5 audit): isolated per-session setup/cleanup; no global config mutation.
- `docs/architecture/aucteris-owned-capabilities.md`: binding boundary/constraints; update only when the user approves an architecture change.

## Task 1: Simplify Creation and Keep Overview Editing Complete

**Files:**
- Modify: `apps/desktop/src/presentation/ui/dialog.rs`
- Modify: `apps/desktop/src/presentation/ui/dialog/bot_form.rs`
- Modify: `apps/desktop/src/presentation/ui/dialog/lifecycle.rs`
- Existing overview entry point: `apps/desktop/src/presentation/ui/bot_panel.rs`

**Interfaces:**
- `BotForm::new` starts with base fields visible and advanced settings collapsed.
- `BotForm::from_bot` starts with saved advanced settings visible.
- Tab order for create: Name → Role → Instructions → Advanced toggle → provider and identity controls. Expanded advanced fields follow the toggle. Edit exposes all settings without hiding saved values.

- [x] **Step 1: Add tests** for collapsed-on-create, visible-on-edit state, and base/expanded Tab order.
- [x] **Step 2: Run the tests**, observe expected failure before the UI change.
- [x] **Step 3: Implement progressive disclosure**, keeping existing profile submissions unchanged.
- [x] **Step 4: Verify** `cargo fmt --all --check`, `cargo test -p aucteris-desktop`, and Impeccable detector on changed UI targets.
- [ ] **Step 5: Verify overview affordance** by running the app or a GPUI test: edit control from the bot overview opens full settings, and keyboard activation opens/closes the advanced disclosure.

## Task 2: Persist Profiles Under Aucteris-Owned Domain Contracts

**Files:**
- Modify: `apps/desktop/src/domain/model.rs`
- Modify: `apps/desktop/src/infrastructure/storage.rs`
- Modify: `apps/desktop/src/application/engine.rs`

**Interfaces:**
- Persist name, role, instructions, personality, response style and working method under Aucteris-owned profile state.
- Legacy profiles without advanced fields load with empty advanced settings; no plugin assignment is inferred from profile text.

- [ ] **Step 1: Write failing migration tests** for legacy bot JSON and round-trip every profile field.
- [ ] **Step 2: Run** `cargo test -p aucteris-desktop legacy_profile`; confirm the missing assertion fails.
- [ ] **Step 3: Add/update serde defaults and profile round-trip** without changing unrelated settings.
- [ ] **Step 4: Run** `cargo test -p aucteris-desktop` and `cargo fmt --all --check`.

## Task 3: Keep Specialization Prompt Separate From Capability Grants

**Files:**
- Modify: `apps/desktop/src/application/engine.rs`
- Tests: same module or focused prompt module

**Interfaces:**
- Prompt composition consumes only the saved bot profile and user request.
- Plugin identifiers/permissions are not synthesized by parsing role/instructions.
- Prompt labels retain clear precedence and do not claim unavailable skills or connectors.

- [ ] **Step 1: Add failing tests** that role/instructions/personality affect prompt composition but do not create a plugin grant.
- [ ] **Step 2: Run** `cargo test -p aucteris-desktop personalization`; confirm the relevant new assertion fails.
- [ ] **Step 3: Extract or document profile prompt assembly** as an Aucteris-owned function and ensure no plugin grant is inferred from text.
- [ ] **Step 4: Run** desktop tests and inspect an exact composed prompt fixture.

## Task 4: Define Aucteris-Owned Plugin Contracts and Resolver

**Files:**
- Modify/create: `crates/capabilities/Cargo.toml`, `crates/capabilities/src/lib.rs`
- Modify: root `Cargo.toml` workspace members/dependencies
- Tests: `crates/capabilities/src/lib.rs`

**Interfaces:**
- `PluginManifest { id, display_name, kind, tools }`
- `PluginAssignment { bot_id, plugin_id, enabled, allowed_tools }`
- `Availability::{Available, Unavailable}` is supplied by the adapter, never guessed by the resolver.
- `PluginCatalog::register`, `assign`, `remove_assignment`, `resolve_for_session(bot_id, availability)`.
- `PluginResolution` separates `effective` from assigned-but-unavailable plugins.
- Reject duplicate plugin/tool IDs, unknown plugin IDs and grants of undeclared tools.

- [x] **Step 1: Add failing tests** for unassigned/disabled exclusion, unsupported unavailability, allowed-tool narrowing and assignment removal.
- [ ] **Step 2: Run** `cargo test -p aucteris-capabilities`; confirm failure before implementation.
- [ ] **Step 3: Implement** a provider-neutral catalog/resolver with no Komet, harness, Composio or network dependency.
- [ ] **Step 4: Run** `cargo test -p aucteris-capabilities` and inspect `cargo tree -p aucteris-capabilities`.
- [ ] **Step 5: Review contract for persistence and multi-user ownership** before connecting it to desktop storage.

## Task 5: Prove Session-Scoped Runtime Isolation Before Providing Plugins

**Files:**
- Audit read-only: `crates/harness/src/session.rs`, `crates/harness/src/mission.rs`, selected runtime driver source and Komet integration behavior.
- Modify only after audit: Aucteris adapter modules, not global CLI configuration.
- Tests: temp home/config directories and fake runtime adapter.

**Interfaces:**
- Aucteris adapter accepts `PluginResolution` and returns a per-session preparation result plus verified `Availability`.
- Preparation must not mutate home/global config; temporary files/processes are scoped and cleaned on success, error, cancellation and panic/drop paths where possible.
- If a driver cannot isolate plugin config, return unavailable; do not pass unverified global flags or mutate shared config.

- [ ] **Step 1: Inventory runtime-specific injection mechanisms** and mark each verified, unsupported or unknown; include Claude Code, Codex, OpenCode, Devin, Grok and Gemini only where present.
- [ ] **Step 2: Add isolation tests first** using a temporary home and snapshot of shared config before/after session setup.
- [ ] **Step 3: Implement only a verified per-session adapter**; do not implement Composio transport yet.
- [ ] **Step 4: Test cleanup** on success, launch error, user interruption and adapter error.
- [ ] **Step 5: Run** `cargo test -p aucteris-harness`, `cargo check -p aucteris-desktop`, and isolation fixtures.

## Task 6: Persist Catalog and Per-Bot Assignments in Aucteris

**Files:**
- Modify: `apps/desktop/src/domain/model.rs`, `apps/desktop/src/infrastructure/storage.rs`
- Modify: `apps/desktop/src/application/engine.rs`
- Modify: `crates/capabilities/` only if stable serialization contracts are needed

**Interfaces:**
- Aucteris persistence owns plugin manifests/registrations and assignments, separate from bot role/instructions.
- Storage failures for plugin catalog never prevent legacy bots/chats from loading; invalid assignment is quarantined/rejected without widening access.

- [ ] **Step 1: Write failing storage tests** for fresh empty catalog, round-trip, removed plugin, unknown assigned plugin and old workspace files.
- [ ] **Step 2: Run focused storage tests** and verify the expected failure.
- [ ] **Step 3: Add versioned/defaulted storage and domain conversion** with conservative invalid-state handling.
- [ ] **Step 4: Run** `cargo test -p aucteris-desktop` and `cargo test -p aucteris-capabilities`.

## Task 7: Configure Skills and Plugins From the Bot Overview

**Files:**
- Modify: `apps/desktop/src/presentation/ui/bot_panel.rs`
- Modify: `apps/desktop/src/presentation/ui/action.rs`, `apps/desktop/src/presentation/ui/shell/actions.rs`
- Modify: `apps/desktop/src/application/engine.rs`
- Tests: domain/actions/storage and GPUI view tests where available

**Interfaces:**
- Overview edits profile and lists observed use separately from assigned and available capabilities.
- Add/remove/enable operations update Aucteris-owned assignments and trigger re-resolution for the next session.
- Capability status has explicit available/unavailable/error states; secrets are never rendered.

- [ ] **Step 1: Add failing tests** for observed-vs-assigned labels, per-bot assignment and removing a capability.
- [ ] **Step 2: Implement overview controls** using Aucteris catalog/resolver, retaining existing edit-profile action.
- [ ] **Step 3: Add truthful empty/loading/error states** and confirmation only for destructive removal or secret revocation.
- [ ] **Step 4: Run desktop tests and UI detector; inspect overview at app runtime.**

## Task 8: Add Skills Import/Discovery as an Aucteris-Owned Workflow

**Files:**
- Add focused modules under `crates/capabilities/src/skills/` or a dedicated local module, based on the Task 5 isolation result.
- Modify desktop overview actions and storage only for the finalized import/assignment path.
- Tests: skill manifest parser, path traversal/symlink safety, import and removal.

**Interfaces:**
- Skills are detected/imported into Aucteris-managed storage, not global Claude Code or user skill directories.
- Skill metadata (name, description, source/license attribution when available) is separated from its path/content.
- Removing a skill cannot delete user-owned source files; it removes only Aucteris-owned copies/references.

- [ ] **Step 1: Audit skills already present/detected in saved history** and decide supported import formats; do not infer or auto-assign from tool history.
- [ ] **Step 2: Add failing parser and isolation tests** for valid manifests, malformed files, traversal, symlinks and user-owned source preservation.
- [ ] **Step 3: Implement Aucteris-managed import/detection and explicit per-bot assignment.**
- [ ] **Step 4: Run skills, storage and desktop tests.**

## Task 9: Add Connectors (Composio/MCP) Behind the Same Aucteris Contract

**Files:**
- Add connector/runtime service modules under `crates/capabilities/` or a focused Aucteris service crate.
- Modify desktop settings/overview UI, secret storage integration and the session adapter.
- Tests: fake connector service, authorization narrowing, secrets handling, timeout and cleanup.

**Interfaces:**
- Connector service credentials and authorization stay in Aucteris-owned secret storage.
- Per-bot assignment and tool allowlist resolve through the same neutral `PluginResolution`.
- The runtime sees only permitted tool names and short-lived credentials/session endpoints required for those tools.
- Connector service failure is surfaced as unavailable; no fallback to unaudited global MCP config.

- [ ] **Step 1: Decide connector hosting/transport** after the Task 5 adapter audit; compare in-process MCP, local session service and remote Composio API against isolation and lifecycle needs.
- [ ] **Step 2: Add failing security tests** for unassigned bot, denied tool, expired credential, cross-bot session token and secret redaction.
- [ ] **Step 3: Implement selected connector transport** behind Aucteris contracts; keep provider-specific translation in runtime adapters.
- [ ] **Step 4: Run connector/capability/desktop tests and inspect logs for secret leakage.**

## Task 10: Whole-Flow Verification and Architecture Review

**Files:** all files changed above; no unrelated cleanup.

- [ ] **Step 1: Verify** create-basic, expand-advanced, create, overview edit and profile prompt behavior end-to-end.
- [ ] **Step 2: Verify** skill/connector import, assignment, allowlist, resolution, usage history and removal.
- [ ] **Step 3: Verify** global Claude Code and other runtime configuration is unchanged before/after each integration test.
- [ ] **Step 4: Run** `cargo fmt --all --check`, `cargo test -p aucteris-desktop`, `cargo test -p aucteris-harness`, `cargo test -p aucteris-capabilities`, and targeted `cargo check` for changed packages.
- [ ] **Step 5: Run** `git diff --check`, inspect changed paths and ensure existing unrelated local modifications remain untouched.
- [ ] **Step 6: Update architecture docs only to reflect verified behavior; label any remaining runtime as unavailable rather than claiming support.**
