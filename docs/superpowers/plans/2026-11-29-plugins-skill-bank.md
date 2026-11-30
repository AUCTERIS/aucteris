# Skills bank implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the Skills page and safe app-owned skill bank described in the v1 spec, then make installed skills selectable and available to bots at run time.

**Architecture:** Keep filesystem discovery/import/removal/materialization in `apps/desktop/src/infrastructure/skills.rs`. The shell owns current page, search/filter/selection state; presentation renders two tabular card lists and the detail panel using existing GPUI theme/widgets. The domain persists installed skill names on bots and the engine materializes them before execution.

**Tech Stack:** Rust 2024, GPUI, serde, sha2 (only if no existing hash dependency can provide a stable content digest).

**Spec:** `docs/superpowers/specs/2026-11-29-plugins-skill-bank-design.md`

## Global Constraints

- Skills added to the app are copied into `<data_dir>/skills`; source skills are never modified.
- Bots may use only skills installed in the app-owned directory.
- Existing persisted bots deserialize with an empty skill list.
- A missing selected skill never fails a bot run.
- No connector UI or role-based recommendations in v1.
- App-owned filesystem actions must reject path traversal and symlink escapes.
- Each task ends with tests and a separate commit.

## Review Focus

- Duplicate names across sources: one row, all distinct sources, stable primary source.
- Nested files changed while SKILL.md frontmatter is unchanged: content hash detects update.
- Invalid frontmatter, unreadable entries, or unavailable roots: scan remains usable.
- Crafted names and symlinked entries: add/remove never escape the owned directories.
- Existing bot state without `skills`: loads with an empty list.

---

### Task 1: Safe discovery and app-owned skill operations

**Files:** `apps/desktop/src/infrastructure/skills.rs`; `apps/desktop/Cargo.toml` only if a SHA-256 dependency is needed.

**Interfaces:** `Skill { name, description, sources, source_paths, path, hash, owner }`; `discover()`, testable `discover_in(roots)`, `installed(data_dir)`, `skill_add(data_dir, name, source)`, `skill_remove(data_dir, name)`, and `materialize(bank, names, workspace)`.

- [ ] Write tests first for multi-root duplicate aggregation, fake-HOME root discovery, deterministic full-directory hashes, add-copy/source-unchanged, update changed content, removal, missing skill, invalid name, and symlink escape.
- [ ] Run targeted tests and observe expected failures.
- [ ] Implement discovery, frontmatter parser, deterministic SHA-256 hashing of relative paths and file bytes, validated copy/remove, app-owned source metadata, and workspace materialization.
- [ ] Run `cargo test -p aucteris-desktop` and `cargo check -p aucteris-desktop`.
- [ ] Commit `feat(desktop): add safe app-owned skills bank operations`.

### Task 2: Skills page state and navigation

**Files:** `apps/desktop/src/presentation/ui/dialog.rs`, `apps/desktop/src/presentation/ui/dialog/settings.rs`, new `apps/desktop/src/presentation/ui/skills.rs`, `apps/desktop/src/presentation/ui/mod.rs`, `apps/desktop/src/presentation/ui/shell.rs`, `apps/desktop/src/presentation/ui/sidebar.rs`.

**Interfaces:** `Page { Chat, Skills }`; shell state for selected page, skills search, source filter, active tab, and selected skill; `show_skills`; `skills_page`.

- [ ] Add a test proving Skills is not a Settings page and a shell/page behavior test where the existing test architecture permits.
- [ ] Run the targeted regression test and observe failure.
- [ ] Move the preliminary Plugins view out of Settings, add Skills sidebar navigation, render `Skills` top-level page, and restore Chat on chat navigation.
- [ ] Render the two tabs only: `Skills installés` and `Vos skills`; no Connecteurs tab.
- [ ] Run `cargo test -p aucteris-desktop` and `cargo check -p aucteris-desktop`.
- [ ] Commit `feat(desktop): add top-level skills page`.

### Task 3: Search, source filters, unified rows, and detail

**Files:** `apps/desktop/src/presentation/ui/skills.rs`, `apps/desktop/src/presentation/ui/shell.rs`, `apps/desktop/src/presentation/assets.rs`, new `apps/desktop/assets/icons/harness/{codex,claude,opencode,gemini,project}.svg`.

**Interfaces:** source filter labels in stable order; display helpers for metadata and source marks; selection opens a read-only detail panel containing full SKILL.md text.

- [ ] Add tests for search matching name/description case-insensitively, both installed/external tabs, source filter including `Tous`, one-line description clamp helper, metadata labels, and same-name one-row rendering data.
- [ ] Run tests and observe failure.
- [ ] Implement both lists with the shared component, source mark overlaps (max three), fallback monograms, query/filter logic, selected-row detail, and empty states.
- [ ] Ensure imported copies do not appear as external sources and project scan roots are included.
- [ ] Run `cargo test -p aucteris-desktop` and `cargo check -p aucteris-desktop`; check SVGs are self-authored marks, not unverified official logos.
- [ ] Commit `feat(desktop): add skill search filters and details`.

### Task 4: Add/update/remove actions and refreshed state

**Files:** `apps/desktop/src/presentation/ui/action.rs`, `apps/desktop/src/presentation/ui/shell/actions.rs`, `apps/desktop/src/presentation/ui/skills.rs`, `apps/desktop/src/presentation/ui/shell.rs`.

- [ ] Add tests for Added/Update/Remove status mapping based on selected source hash and installed hash.
- [ ] Run tests and observe failure.
- [ ] Implement `Ajouter`, `Ajouté`, `Mettre à jour`, `Retirer`, confirmation before removal, copy from explicitly selected source (default stable primary), and rescan/refresh state after successful operations.
- [ ] Keep errors visible and source files unchanged on failed or successful actions.
- [ ] Run `cargo test -p aucteris-desktop` and `cargo check -p aucteris-desktop`.
- [ ] Commit `feat(desktop): import update and remove skills`.

### Task 5: Persist installed skill selection on bots

**Files:** `apps/desktop/src/domain/model.rs`, `apps/desktop/src/infrastructure/storage.rs`, `apps/desktop/src/presentation/ui/dialog.rs`, `apps/desktop/src/presentation/ui/dialog/bot_form.rs`, `apps/desktop/src/presentation/ui/dialog/lifecycle.rs`, `apps/desktop/src/presentation/ui/shell/actions.rs`, `apps/desktop/src/presentation/ui/action.rs`, `apps/desktop/src/presentation/ui/bot_panel.rs`.

**Interfaces:** `Bot.skills: Vec<String>`; persisted default empty; form/panel allow only names in app-installed skill set.

- [ ] Add tests for toggle attach/detach, old persisted bot lacking key, round-trip persistence, and form filtering to installed entries only.
- [ ] Run tests and observe failure.
- [ ] Implement persistence and creation/edit/panel skill selection, retaining only currently installed names when saving.
- [ ] Run `cargo test -p aucteris-desktop` and `cargo check -p aucteris-desktop`.
- [ ] Commit `feat(desktop): assign installed skills to bots`.

### Task 6: Materialize selected skills and inject prompt references

**Files:** `apps/desktop/src/application/engine.rs`, `apps/desktop/src/presentation/ui/shell/run.rs`, and `apps/desktop/src/infrastructure/skills.rs` if needed.

- [ ] Add tests for prompt path entries and successful workspace copy, including absent selected skill not failing the run.
- [ ] Run tests and observe failure.
- [ ] Pass selected bot skills in `BotRunConfig`, copy from `<data_dir>/skills` into `<workspace>/.aucteris/skills/` before each run, refresh on hash change, and append skill references to composed prompt.
- [ ] Run `cargo test -p aucteris-desktop`, `cargo check -p aucteris-desktop`, and `cargo fmt --all -- --check`.
- [ ] Commit `feat(desktop): provide assigned skills to bot runs`.
