# Octelis Framework Port Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build Octelis from the useful framework already developed in Komet by porting selected sources into this repository, adapting them as Octelis code, and removing all build/runtime dependencies on the Komet project.

**Architecture:** Audit Komet's framework and provenance, then copy/port the selected runtime/session crates into Octelis' local workspace, rename and adapt their public contracts, wire Octelis runtimes/UI/permissions, and only then remove Git dependencies. Shared third-party crates and versions are allowed; no Cargo path/Git dependency or runtime call to Komet is allowed.

**Tech Stack:** Existing Rust 2024 workspace, Tokio, serde, futures, async-trait, GPUI and the runtime/process/sandbox infrastructure already present in the Aucteris checkout.

**Spec:** `docs/superpowers/specs/2026-11-25-aucteris-owned-runtime-design.md`

## Global Constraints

- Treat `../komet` as a **read-only source project**; never change its files or Git state.
- Port useful framework source into this workspace; do not add a `komet-*` Git dependency, Komet path dependency, subprocess call to Komet, or shared workspace coupling.
- Komet's `LICENSE` says Komet is a MIT-licensed fork of `zeronsh/comet`, also MIT. Check provenance before copying substantial modules; preserve applicable notices. If user requires no inherited obligations for a portion, rewrite that portion cleanly rather than removing required notices.
- Sharing dependencies like `tokio`, `serde`, or GPUI is expected and does not make Octelis depend on the Komet project.
- Retain features when the source/runtime supports them; represent unsupported runtime capabilities honestly.
- Folder grants migrate conservatively to Read-only. No silent privilege expansion.
- Permission enforcement must cover file tools and command/process access before a targeted grant is shown as active.
- Preserve the user's uncommitted edits and unrelated files. Do not reset or clean the repository.
- Checkout path currently says `aucteris`; product identity is intended to become `Octelis`. Renames must preserve existing profile/data access and remain reviewable.

## Review Focus

- **Komet fork provenance**: upstream-derived vs Komet-authored sections — inspect origin/history and MIT notices before port; keep a provenance record as part of the port task.
- **Subtree/workspace coupling**: source uses relative paths, build scripts, generated assets or Komet app config — run builds from Octelis with Komet checkout unavailable.
- **Runtime protocol drift**: malformed/partial CLI output and EOF — per-adapter fixture tests.
- **Interrupt/revocation race**: process tree survives or parked permission outlives run — test cancellation and cleanup.
- **Permission bypass**: symlink escape, invalid target, or shell command reaches unapproved path — fail-closed authorization and integration tests.
- **Old data and identity rename**: existing data directory/profile/session remains discoverable; test migration from current Aucteris JSON state.

---

## File and Port Responsibilities

- Read-only source audit: `../komet/Cargo.toml`, `../komet/crates/proto`, `../komet/crates/harness`, selected `../komet/crates/engine` modules, CLI drivers/tests, `../komet/LICENSE`, Git history.
- Local integration: `crates/harness/**`, `crates/core/**` and workspace manifests. Port only the selected framework/runtime code; keep Octelis-specific wrappers and domain policies separate.
- Desktop product: `apps/desktop/src/domain/**`, `application/**`, `infrastructure/**`, `presentation/ui/**`.
- Identity/data compatibility: root and app manifests, app metadata/assets, `AppStorage::data_dir`, docs and user-facing strings.
- License/provenance: preserve required source notices; update `THIRD_PARTY_NOTICES.md` or equivalent if needed. Don't copy Komet branding/site/UI unless independently selected for Octelis.

## Task 1: Audit Komet Framework, Provenance and Octelis Gaps

**Files:**
- Read only: `../komet/Cargo.toml`, `../komet/crates/{proto,harness,engine}/**`, runtime drivers and tests
- Read only: `../komet/LICENSE`, Git history and applicable upstream notices
- Modify: this plan only if the audit reveals scope changes

**Interfaces:** Produce a module map (source path → Octelis destination → needed behavior → dependency set → provenance/license note) and runtime capability matrix. No product code changes.

- [ ] **Step 1: Enumerate** runtime, session, event, approval, steering, questions, and mission components used by Komet and compare them to Aucteris consumers.
- [ ] **Step 2: Trace provenance** of the proposed modules using Git history/blame and the fork notice; distinguish original Komet changes, inherited Comet portions, and third-party code/assets.
- [ ] **Step 3: Build a dependency graph** for selected modules and identify build scripts/generated code/assets that assume a Komet workspace root.
- [ ] **Step 4: Produce a runtime capability table** from source behavior and public runtime docs/tests; label unknown rather than guess.
- [ ] **Step 5: Confirm** that the selected sources can be ported while retaining required notices, or mark any section for clean-room replacement; do not proceed with copying if ownership/licensing cannot be established.

## Task 2: Port Protocol and Shared Runtime Types into Octelis

**Files:**
- Create/port: local Aucteris-owned modules under `crates/harness/src/` (starting with `protocol.rs`/event model)
- Modify: `crates/harness/Cargo.toml`, `crates/harness/src/lib.rs`
- Modify: workspace dependencies only when required by the selected local code
- Tests: protocol and serialization tests in `crates/harness`

**Interfaces:** Octelis-local equivalents of session request, runtime event, permission request/decision, tool event, session identity, capabilities and adapter errors. No public desktop module imports a Komet crate.

- [ ] **Step 1: Add characterization tests** for existing consumers' event and permission expectations before replacing the external types.
- [ ] **Step 2: Port the selected Komet framework modules** into Octelis-local source paths, preserving necessary MIT notices and recording provenance; rename package/module/API names to Aucteris/Octelis concepts.
- [ ] **Step 3: Adapt** serialized types and compatibility shims to Aucteris desktop state and core runtime contracts.
- [ ] **Step 4: Run** `cargo test -p aucteris-harness` and `cargo check -p aucteris-harness`; check no new source requires a Komet workspace path.

## Task 3: Integrate Local Session Orchestration

**Files:**
- Modify/port: `crates/harness/src/session.rs`, `crates/harness/src/lib.rs`
- Modify: `apps/desktop/src/application/session.rs`, `application/engine.rs`
- Tests: harness session lifecycle tests and desktop engine tests

**Interfaces:** Octelis-local backend selection and sessions support start, events, stop, permission/question response, resume and steering according to each adapter's capability declaration.

- [ ] **Step 1: Add characterization tests** for current chat behavior: start, streamed text/tool events, resume id, stop, pending permission cleanup and question responses.
- [ ] **Step 2: Replace** external Komet session imports with the local port; initially preserve behavior before altering product semantics.
- [ ] **Step 3: Add or adapt** fake-backend tests for event forwarding, interrupt, parked approval cleanup and unsupported steering.
- [ ] **Step 4: Verify** `cargo test -p aucteris-harness` and `cargo check -p aucteris-desktop`.

## Task 4: Port Runtime Drivers and Core Bridge

**Files:**
- Port/adapt: selected driver modules from Komet into `crates/harness/src/runtime/` or current equivalent
- Modify: `crates/harness/src/cli_backend.rs`, `crates/harness/src/mission.rs`
- Tests: per-driver fixtures and core bridge/mission integration tests

**Interfaces:** Drivers implement local Octelis backend traits; `RuntimeCapabilities` reflects the real CLI/sandbox behavior. `aucteris-core::RuntimeAdapter` remains available for supervised mission execution.

- [ ] **Step 1: Add fixtures** for each runtime's protocol startup, text, tool progress, permissions, questions, finish/error, malformed output and EOF using known protocol examples.
- [ ] **Step 2: Port** only drivers needed by the current product catalog; keep each driver independent and remove Komet workspace assumptions, absolute source paths and build-time Komet lookups.
- [ ] **Step 3: Adapt** CLI fallback and mission bridge to local runtime/event types without losing core process supervision.
- [ ] **Step 4: Test** normal output, session resume only where supported, interruption/process-tree cleanup, permission fallbacks and declared limitations per runtime.
- [ ] **Step 5: Run** `cargo test -p aucteris-harness` and `cargo check -p aucteris-core -p aucteris-desktop`.

## Task 5: Integrate Bot Permission Model, Enforcement and Revocation

**Files:**
- Modify: `apps/desktop/src/domain/model.rs`, `infrastructure/storage.rs`, `application/engine.rs`
- Modify only if needed: `crates/core/src/sandbox/**`, local runtime adapter enforcement modules
- Tests: domain, storage, core sandbox and adapter integration tests

**Interfaces:** `FolderGrant { path, read, write }`; centralized authorization for `(bot, run, canonical target, action)`; capability-gated enforcement and revocation.

- [ ] **Step 1: Add failing tests** for ReadOnly/WorkspaceWrite/DangerFullAccess, Read-only vs Write-only grants, legacy migration, symlink escape, invalid paths and overlapping path policy.
- [ ] **Step 2: Add tests** for one-shot expiration, persistent explicit grant, no automatic scope widening, grant edit/removal and active-run revoke/interrupt.
- [ ] **Step 3: Port/adapt** Komet-inspired sandbox/session mechanics into Octelis only where provenance allows, but enforce the bot's own policy at an Aucteris-owned boundary.
- [ ] **Step 4: Test shell/process bypass**: if a runtime's shell can escape the allowed paths, report targeted grants unsupported/inactive and do not pass them as effective permissions.
- [ ] **Step 5: Verify** existing and new storage migrations; old folders become Read-only; active run stops when hot revoke cannot be proven.

## Task 6: Adapt Octelis Approval UX and Permission Center

**Files:**
- Modify: `apps/desktop/src/presentation/ui/bot_panel.rs`
- Modify: `apps/desktop/src/presentation/ui/chat/cards.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs`, `shell/actions.rs`, `ui/action.rs`
- Tests: desktop state/presentation tests

**Interfaces:** UI consumes local permission request/decision and runtime capability types, never external Komet types.

- [ ] **Step 1: Add tests** that pending approval shows the exact operation and full target path; denial leaves permissions unchanged.
- [ ] **Step 2: Add tests** that “Autoriser une fois” does not persist; “Ajouter ce dossier…” offers explicit Read/Write choices only when enforceable; saved grants are listed separately.
- [ ] **Step 3: Adapt** panel to show requested/effective level, private workspace, folder Read/Write, exclusions, runtime limitations and inactive-grant state.
- [ ] **Step 4: Adapt** approval cards to show **Autoriser une fois**, **Ajouter ce dossier avec les droits choisis**, **Refuser**, and disable/explain persistent choices when capabilities are unsupported.
- [ ] **Step 5: Verify** active-run permission removal/edit stops the run when runtime cannot revoke immediately; keyboard/focus/disabled states follow existing GPUI design conventions.

## Task 7: Rename Product Identity to Octelis and Preserve User Data

**Files:**
- Modify: root/app `Cargo.toml` manifests, app labels, metadata, icons/resources and `ARCHITECTURE.md`
- Modify: `apps/desktop/src/infrastructure/storage.rs` data-dir resolution
- Modify: docs and ADR current-state language
- Tests: identity/data-directory migration tests

**Interfaces:** New identity says Octelis; old `aucteris` data remains discoverable and migrates without deleting prior data.

- [ ] **Step 1: Inventory** current package names, executable names, application IDs, XDG data paths, config paths, title strings, icons and links. Separate internal crate IDs from user-facing identifiers.
- [ ] **Step 2: Add tests** that a first-run Octelis install loads/migrates old Aucteris state without losing bots/chats/permissions.
- [ ] **Step 3: Rename** user-visible/product metadata and only those package/executable identifiers that the user needs changed; preserve internal crate names where rename would add risk without user value.
- [ ] **Step 4: Update** current architecture docs and mark old Aucteris decisions as superseded where appropriate; retain historical context and required license notices.
- [ ] **Step 5: Verify** app build and state migration with isolated temporary XDG directories.

## Task 8: Remove Komet Build/Runtime Coupling and Audit Notices

**Files:**
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/harness/Cargo.toml` and affected local manifests
- Modify: notices/provenance documentation if needed
- Tests/checks: workspace and static dependency checks

- [ ] **Step 1: Ensure** all code consumers now import the local integrated modules and no pending port requires Komet.
- [ ] **Step 2: Remove** Git dependencies and Komet package entries; regenerate `Cargo.lock`.
- [ ] **Step 3: Run** with the Komet checkout unavailable or a temporary isolated copy of the Octelis repository; expected build and tests to work without `../komet`.
- [ ] **Step 4: Verify** `cargo tree --workspace` has no Komet package and no manifest has Git/path Komet references; grep active source/build scripts for calls/imports.
- [ ] **Step 5: Audit** MIT notices for copied substantial portions and all third-party license obligations; keep notices in the required locations.

## Task 9: Full Verification and Independent Review

**Files:** all touched files; no unrelated cleanup

- [ ] **Step 1: Run** `cargo fmt --all --check`.
- [ ] **Step 2: Run** `cargo check --workspace --all-targets` with `.cargo/config.toml` job cap unchanged.
- [ ] **Step 3: Run** `cargo test --workspace` and report every failure, including pre-existing ones.
- [ ] **Step 4: Run** permission/security tests for path canonicalization, symlinks, shell bypass, one-time/persistent approvals and revocation.
- [ ] **Step 5: Run** static searches and `cargo tree` proving no functional Komet dependency and confirm the original `../komet` worktree is untouched.
- [ ] **Step 6: Review** product identity, migration/data retention, actual runtime capability claims and license notices before declaring completion.
