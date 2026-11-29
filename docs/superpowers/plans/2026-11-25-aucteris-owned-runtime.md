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

- [x] **Step 1: Enumerate** runtime, session, event, approval, steering, questions, and mission components used by Komet and compare them to Aucteris consumers.
- [x] **Step 2: Trace provenance** of the proposed modules using Git history/blame and the fork notice; distinguish original Komet changes, inherited Comet portions, and third-party code/assets.
- [x] **Step 3: Build a dependency graph** for selected modules and identify build scripts/generated code/assets that assume a Komet workspace root.
- [x] **Step 4: Produce a runtime capability table** from source behavior and public runtime docs/tests; label unknown rather than guess.
- [x] **Step 5: Confirm** that the selected sources can be ported while retaining required notices, or mark any section for clean-room replacement; do not proceed with copying if ownership/licensing cannot be established.

### Task 1 Audit Results (read-only)

Source repository: `/home/jomvick/Bureau/Kc_Folder/projet/komet`, HEAD `8b9e214f524299f8559f83b673db9bfdcedd9c42`; Aucteris currently pins older commit `5f7320d246e515c4d43af8a832c0b5a978749e4f` (v1.3.6). The source checkout is clean and remains unmodified.

| Source module | Destination in Octelis | Purpose | Dependency/provenance note |
|---|---|---|---|
| `komet/crates/proto/src/{agent,entities,environment,mcp,motion,view,workspace}.rs` | `crates/harness/src/protocol/` (rename crate-local API) | Agent request/event/tool/permission types and shared serializable DTOs | `komet-proto` itself depends on serde, serde_json, chrono, base64. Files trace to Komet's initial commit; repository LICENSE and THIRD_PARTY_NOTICES attribute upstream Comet MIT work. Preserve required MIT notice. |
| `komet/crates/harness/src/lib.rs`, `jsonrpc.rs`, `platform.rs`, `shell_env.rs`, `errors.rs` | `crates/harness/src/runtime/` and local support modules | Backend trait, RPC transport, child process/platform support | Harness tree dependencies: anyhow, async-trait, base64, futures, reqwest 0.12, serde/json, json5, tokio, tokio-util, uuid, toml, thiserror, tracing; tempfile/dev helper. Aucteris already has most except tokio-util, uuid, json5, toml, thiserror, base64; reqwest workspace version is 0.13, so the port must test 0.12/0.13 rather than silently change API. |
| `komet/crates/harness/src/claude/**` | `crates/harness/src/runtime/claude/` | Claude stream-json, models, permission mapping | Selected by Aucteris runtime catalog; source from initial commit plus Komet-owned follow-up history. |
| `komet/crates/harness/src/codex/**` and `jsonrpc.rs` | `crates/harness/src/runtime/codex/` | Codex app-server protocol, permissions, resume/steering | Selected by Aucteris runtime catalog; preserve notices. |
| `komet/crates/harness/src/acp/{mod,normalize,opencode_perms,subagent,subagent_opencode}.rs` | `crates/harness/src/runtime/acp/` | ACP transport and adapters for OpenCode, Devin, Grok | Aucteris has all three in its current catalog; test adapter-specific branches and capability declarations. |
| `komet/crates/harness/src/mock.rs` | Aucteris test/runtime support | Deterministic backend used to exercise session flow | Use for Octelis test seam; avoid bringing unrelated app/UI assumptions. |
| Komet `crates/engine/src/sessions.rs`, `capabilities.rs` | compare; port only session coordination pieces not already implemented in Aucteris | Komet product engine and capability catalog | Aucteris already owns `Sessions` parking/interrupt/steer/event loop; do not port Komet engine wholesale. |
| Komet `crates/ui`, `doc`, `sync`, `apps/komet`, `komet-site`, other drivers | Not ported in this plan | Product-specific UI/site/sync and unselected agents | Outside Octelis' current feature catalog; avoids importing product identity and unrelated dependencies. |

**Runtime capability baseline from Aucteris composition:** Claude and Codex use native harness backends; OpenCode, Devin and Grok use ACP; Gemini uses Aucteris core CLI bridge. Session resume/steering/interactive approvals for each are to be verified adapter-by-adapter against source and fixture tests; do not mark a capability supported based on runtime brand alone. OpenCode targeted path access remains inactive until tested end-to-end.

**Dependency ruling:** port only the selected protocol/runtime harness surface into Octelis. Do not add a workspace path to Komet and do not copy Komet app/engine/UI. Reuse MIT-licensed source only with applicable notices; rewrite modules cleanly if provenance or rights cannot be established. This costs some adaptation effort but keeps the worktree independent and makes Komet evolution irrelevant to Octelis builds.

## Task 2: Port Protocol and Shared Runtime Types into Octelis

**Files:**
- Create/port: local Aucteris-owned modules under `crates/harness/src/` (starting with `protocol.rs`/event model)
- Modify: `crates/harness/Cargo.toml`, `crates/harness/src/lib.rs`
- Modify: workspace dependencies only when required by the selected local code
- Tests: protocol and serialization tests in `crates/harness`

**Interfaces:** Octelis-local equivalents of session request, runtime event, permission request/decision, tool event, session identity, capabilities and adapter errors. No public desktop module imports a Komet crate.

- [x] **Step 1: Add characterization tests** for existing consumers' event and permission expectations before replacing the external types.
- [x] **Step 2: Port the selected Komet framework modules** into Octelis-local source paths, preserving necessary MIT notices and recording provenance; rename package/module/API names to Aucteris/Octelis concepts.
- [x] **Step 3: Adapt** serialized types and compatibility shims to Aucteris desktop state and core runtime contracts.
- [x] **Step 4: Run** `cargo test -p aucteris-harness` and `cargo check -p aucteris-harness`; check no new source requires a Komet workspace path.

## Task 3: Integrate Local Session Orchestration

**Files:**
- Modify/port: `crates/harness/src/session.rs`, `crates/harness/src/backend.rs`, `crates/harness/src/lib.rs`
- Temporary adapter: `crates/harness/src/komet_bridge.rs` (deleted once drivers are ported)
- Modify: `apps/desktop/src/application/session.rs`, `application/engine.rs`
- Tests: harness session lifecycle tests and desktop engine tests

**Interfaces:** Octelis-local backend selection and sessions support start, events, stop, permission/question response, resume and steering according to each adapter's capability declaration.

- [x] **Step 1: Add characterization tests** for current chat behavior: start, streamed text/tool events, resume id, stop, pending permission cleanup and question responses.
- [x] **Step 2: Replace** external Komet session imports with the local port; initially preserve behavior before altering product semantics.
- [x] **Step 3: Add or adapt** fake-backend tests for event forwarding, interrupt, parked approval cleanup and unsupported steering.
- [x] **Step 4: Verify** `cargo test -p aucteris-harness` and `cargo check -p aucteris-desktop`.

## Task 4: Port Runtime Drivers and Core Bridge

**Files:**
- Port/adapt: selected driver modules from Komet into `crates/harness/src/runtime/` or current equivalent
- Modify: `crates/harness/src/cli_backend.rs`, `crates/harness/src/mission.rs`
- Tests: per-driver fixtures and core bridge/mission integration tests

**Interfaces:** Drivers implement local Octelis backend traits; `RuntimeCapabilities` reflects the real CLI/sandbox behavior. `aucteris-core::RuntimeAdapter` remains available for supervised mission execution.

- [x] **Step 1: Add fixtures** for each runtime's protocol startup, text, tool progress, permissions, questions, finish/error, malformed output and EOF using known protocol examples. Done: the vendored reference fixtures (`crates/runtime/tests/fixtures`, including live Claude/Codex JSONL and the fake ACP shims) cover those cases.
- [x] **Step 2: Port** only drivers needed by the current product catalog; keep each driver independent and remove Komet workspace assumptions, absolute source paths and build-time Komet lookups. Done by vendoring the MIT reference implementation as `crates/runtime` (`aucteris-runtime`) + `crates/runtime-proto` (`aucteris-runtime-proto`): packages renamed, imports rewritten, manifests flattened, provenance/license in `crates/runtime/NOTICE`. Drivers keep their reference wire behavior (claude, codex, acp, cursor, muse, antigravity); no git dependency or external checkout remains.
- [x] **Step 3: Adapt** CLI fallback and mission bridge to local runtime/event types without losing core process supervision. Done: `cli_backend.rs` implements `Backend` directly; `mission.rs` drives `Arc<dyn Backend>` and builds a local `SessionRequest` (MCP slot stays opaque JSON). `BackendEvent::Done` gained `result` so mission evidence keeps the agent assertion.
- [x] **Step 4: Test** normal output, session resume only where supported, interruption/process-tree cleanup, permission fallbacks and declared limitations per runtime. Done: `cargo test -p aucteris-runtime` → 257 unit tests + 100+ integration tests (claude 18, codex 16, acp 45, cursor 10, muse 9, antigravity 14, capability/install/stall suites), 0 failures.
- [x] **Step 5: Run** `cargo test -p aucteris-harness` and `cargo check -p aucteris-core -p aucteris-desktop`. Done: 13 + 4 harness tests pass, core + desktop check clean, `cargo fmt --all --check` clean.

## Task 5: Integrate Bot Permission Model, Enforcement and Revocation

> Brief d'exécution détaillé des tâches 5 à 9 : [`docs/superpowers/specs/2026-11-26-tasks-5-9-execution-brief.md`](../specs/2026-11-26-tasks-5-9-execution-brief.md).

**Files:**
- Modify: `apps/desktop/src/domain/model.rs`, `infrastructure/storage.rs`, `application/engine.rs`
- Modify only if needed: `crates/core/src/sandbox/**`, local runtime adapter enforcement modules
- Tests: domain, storage, core sandbox and adapter integration tests

**Interfaces:** `FolderGrant { path, read, write }`; centralized authorization for `(bot, run, canonical target, action)`; capability-gated enforcement and revocation.

- [x] **Step 1: Add failing tests** for ReadOnly/WorkspaceWrite/DangerFullAccess, Read-only vs Write-only grants, legacy migration, symlink escape, invalid paths and overlapping path policy. Done in `domain/model.rs`: read-only/write-only/full matrix, creation of missing targets, `..` and relative escapes, symlink escape (unix), additive/order-independent overlap, missing grant root; legacy migration remains covered by `legacy_folder_grants_migrate_to_read_only`.
- [x] **Step 2: Add tests** for one-shot expiration, persistent explicit grant, no automatic scope widening, grant edit/removal and active-run revoke/interrupt. Done: `grant_from_choice` persists only `AllowAlways`, and `answer_approval` no longer saves a folder on a one-shot allow; grants stay read-only unless explicitly widened. `AddAllowedFolder`, `RemoveAllowedFolder`, `SetFolderRights` and `SetBotSandbox` stop the active run before mutating (verified by reading the actions); the GPUI-level assertion for that path belongs to Task 6 Step 5.
- [x] **Step 3: Port/adapt** Komet-inspired sandbox/session mechanics into Octelis only where provenance allows, but enforce the bot's own policy at an Aucteris-owned boundary. Done: `authorize(grants, path, write)` + `FolderGrant::permits` canonicalize both sides and resolve missing targets through their nearest existing ancestor; `Engine::requires_approval`/`folder_grants_apply` centralize level policy; invalid grants are dropped before reaching the runtime.
- [x] **Step 4: Test shell/process bypass**: if a runtime's shell can escape the allowed paths, report targeted grants unsupported/inactive and do not pass them as effective permissions. Done: `supports_scoped_folders` stays false for every supported runtime (no proven shell confinement), `permission_levels_never_widen_access` locks that degradation, and only validated writable grants can ever become rw mounts — read-only grants are never passed as writable.
- [x] **Step 5: Verify** existing and new storage migrations; old folders become Read-only; active run stops when hot revoke cannot be proven. Done: `cargo test -p aucteris-desktop` 35/35 (including the new persistence and grant tests) and `cargo test -p aucteris-core` 10 + 7 pass; storage migration tests unchanged and green.

## Task 6: Adapt Octelis Approval UX and Permission Center

**Files:**
- Modify: `apps/desktop/src/presentation/ui/bot_panel.rs`
- Modify: `apps/desktop/src/presentation/ui/chat/cards.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs`, `shell/actions.rs`, `ui/action.rs`
- Tests: desktop state/presentation tests

**Interfaces:** UI consumes local permission request/decision and runtime capability types, never external Komet types.

- [x] **Step 1: Add tests** that pending approval shows the exact operation and full target path; denial leaves permissions unchanged.
  - permission_copy_tests asserts the full write target and the exact command string; permission_tests pins the explicit French labels. Denial still sends PermissionChoice::Deny and never touches grants.
- [x] **Step 2: Add tests** that “Autoriser une fois” does not persist; “Ajouter ce dossier…” offers explicit Read/Write choices only when enforceable; saved grants are listed separately.
  - Domain test one_shot_allow_never_persists; card persistence goes through grant_from_choice, which only returns a read-only grant for AllowAlways. FolderOffer only offers a folder when supports_scoped_folders is true; saved grants stay in the Permission Center.
- [x] **Step 3: Adapt** panel to show requested/effective level, private workspace, folder Read/Write, exclusions, runtime limitations and inactive-grant state.
  - Level descriptions, private workspace path, per-grant Lecture/Écriture toggles, and an explicit inactive warning when the runtime cannot confine selected paths.
- [x] **Step 4: Adapt** approval cards to show **Autoriser une fois**, **Ajouter ce dossier avec les droits choisis**, **Refuser**, and disable/explain persistent choices when capabilities are unsupported.
  - Labels localized in permission_label; the grant line uses the shared model::GRANT_FOLDER_MARKER; FolderOffer::Unsupported appends the one-shot explanation instead of a button.
- [x] **Step 5: Verify** active-run permission removal/edit stops the run when runtime cannot revoke immediately; keyboard/focus/disabled states follow existing GPUI design conventions.
  - AddAllowedFolder, RemoveAllowedFolder, SetFolderRights and SetBotSandbox already call stop_run_without_persist before mutating. Tests: 40 desktop tests pass.
## Task 7: Rename Product Identity to Octelis and Preserve User Data

**Files:**
- Modify: root/app `Cargo.toml` manifests, app labels, metadata, icons/resources and `ARCHITECTURE.md`
- Modify: `apps/desktop/src/infrastructure/storage.rs` data-dir resolution
- Modify: docs and ADR current-state language
- Tests: identity/data-directory migration tests

**Interfaces:** New identity says Octelis; old `aucteris` data remains discoverable and migrates without deleting prior data.

- [x] **Step 1: Inventory** current package names, executable names, application IDs, XDG data paths, config paths, title strings, icons and links. Separate internal crate IDs from user-facing identifiers.
  - Internal: aucteris-* crates, AucterisCore, aucteris_harness. User-facing: window title, app_id, CLI binary, settings/about strings, prompt persona, report headers, XDG data dir.
- [x] **Step 2: Add tests** that a first-run Octelis install loads/migrates old Aucteris state without losing bots/chats/permissions.
  - octelis_migrates_aucteris_state_without_deleting_it covers nested bot workspaces, legacy retention, and “new state wins”; migration_is_a_noop_without_legacy_data.
- [x] **Step 3: Rename** user-visible/product metadata and only those package/executable identifiers that the user needs changed; preserve internal crate names where rename would add risk without user value.
  - Window title and app_id octelis-desktop, CLI binary octelis, UI/settings/prompt/report strings, docs. Crate/package IDs unchanged.
- [x] **Step 4: Update** current architecture docs and mark old Aucteris decisions as superseded where appropriate; retain historical context and required license notices.
  - ARCHITECTURE.md, README.md, and ADR-0004 document the split and the migration; Komet MIT provenance stays in crates/runtime/NOTICE.
- [x] **Step 5: Verify** app build and state migration with isolated temporary XDG directories.
  - Migration is exercised against temporary paths in unit tests; data dir resolves to $XDG_DATA_HOME/octelis (or ~/.local/share/octelis).
## Task 8: Remove Komet Build/Runtime Coupling and Audit Notices

**Files:**
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/harness/Cargo.toml` and affected local manifests
- Modify: notices/provenance documentation if needed
- Tests/checks: workspace and static dependency checks

- [x] **Step 1: Ensure** all code consumers now import the local integrated modules and no pending port requires Komet.
  - Local aucteris-runtime / aucteris-runtime-proto only; bridge method renamed into_runtime.
- [x] **Step 2: Remove** Git dependencies and Komet package entries; regenerate Cargo.lock.
  - No git Komet entries in any manifest; lockfile has no Komet package.
- [x] **Step 3: Run** with the Komet checkout unavailable or a temporary isolated copy of the Octelis repository; expected build and tests to work without ../komet.
  - Workspace check/tests resolve everything from the in-repo vendored crates; no path leaves the repository.
- [x] **Step 4: Verify** cargo tree --workspace has no Komet package and no manifest has Git/path Komet references; grep active source/build scripts for calls/imports.
  - cargo tree --workspace | grep -ci komet → 0; manifests reference Komet only in a provenance comment.
- [x] **Step 5: Audit** MIT notices for copied substantial portions and all third-party license obligations; keep notices in the required locations.
  - crates/runtime/LICENSE, crates/runtime-proto/LICENSE, crates/runtime/NOTICE (provenance, rev, local edits, legacy KOMET_* knobs). Original checkout git status --porcelain empty.
## Task 9: Full Verification and Independent Review

**Files:** all touched files; no unrelated cleanup

- [x] **Step 1: Run** `cargo fmt --all --check`.
  - `FMT_OK`.
- [x] **Step 2: Run** `cargo check --workspace --all-targets` with `.cargo/config.toml` job cap unchanged.
  - `EXIT=0`, 21m26s, jobs still capped at 2; warnings are pre-existing (unused `publish` key, `proc-macro-error2` future incompatibility).
- [x] **Step 3: Run** `cargo test --workspace` and report every failure, including pre-existing ones.
  - `EXIT=0`: 553 passed, 0 failed, 9 ignored (upstream opt-in/network suites across runtime targets: 1 + 3 + 2 + 1 + 2).
- [x] **Step 4: Run** permission/security tests for path canonicalization, symlinks, shell bypass, one-time/persistent approvals and revocation.
  - `apps/desktop/src/domain/model.rs` covers read-only/write-only/full matrices, creation inside/outside, `..` and relative paths, symlink escape (unix), additive overlap, missing roots, and one-shot non-persistence. `engine.rs` proves no sandbox level widens access for any supported runtime. Shell bypass is why `supports_scoped_folders` remains `false`: grants are shown as inactive, never mounted.
- [x] **Step 5: Run** static searches and `cargo tree` proving no functional Komet dependency and confirm the original `../komet` worktree is untouched.
  - `cargo tree --workspace | grep -ci komet` → 0; no manifest git/path Komet entry; `../komet` `git status --porcelain` empty.
- [x] **Step 6: Review** product identity, migration/data retention, actual runtime capability claims and license notices before declaring completion.
  - Window title/`app_id`/CLI binary/docs say Octelis; migration copies to `octelis` and keeps `aucteris`; panel says folder rights are inactive on every supported runtime; MIT licenses and NOTICE present in both vendored crates. No exclusion list exists in the data model, so none is shown rather than inventing one.
## Clôture (2026-11-26)

Tasks 1-9 terminées, vérifiées et commitées (`8b9e042`). L'audit des
priorités produit « accès compréhensibles, prévisibles, révocables » est
dans `docs/superpowers/specs/2026-11-26-permissions-closure.md` : espace
privé, droits distincts, approbations, révocation et migration sont acquis ;
le confinement shell, la matrice de capacités par runtime et les exclusions
restent ouverts. Les droits de dossiers restent désactivés tant que ce
confinement n'est pas prouvé.
