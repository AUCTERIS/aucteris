# Plugins & Skill Bank Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn Plugins into a top-level page backed by a harness-agnostic skill bank, and let each bot attach skills that are copied into its workspace and injected into its prompt.

**Architecture:** `Shell` gains a `Page` state so the main pane can render either the chat or the Plugins page. `infrastructure::skills` owns discovery (all harness folders) and materialization (copy into a bot workspace). `Bot.skills` stores names; the bot form and bot panel edit them; `engine::compose_prompt` names them.

**Tech Stack:** Rust 2024, gpui, serde, existing `aucteris-desktop` crate.

**Spec:** `docs/superpowers/specs/2026-11-29-plugins-skill-bank-design.md`

## Global Constraints

- UI copy follows the existing settings/panel voice: short, plain, French only where the spec fixes it (`Connecteurs`, `Vos skills`).
- Every new persisted field deserializes as empty for existing state (`#[serde(default)]`).
- A missing skill is skipped; it never fails a run.
- No new dependency.
- `cargo check -p aucteris-desktop` before every commit; `cargo test -p aucteris-desktop` at the end of each task.

## Review Focus

- A skill with the same name in several harnesses must appear once and list every source, not several times.
- A bot whose runtime is not Claude/OpenCode must still get its skills (the prompt builder has no runtime input; Task 6's test pins it).
- A skill deleted from disk while a bot still references it must not break the run or the panel.
- Re-running a bot must not re-copy unchanged skills endlessly.
- An existing `desktop-state.json` with no `skills` key must load and save unchanged.

---

### Task 1: Make Plugins a top-level page

**Files:**
- Modify: `apps/desktop/src/presentation/ui/dialog.rs` (remove `Plugins` from `SettingsPage` and `PluginsFilter`)
- Modify: `apps/desktop/src/presentation/ui/dialog/settings.rs` (remove `settings_plugins`, `skill_card`, `plugins_empty`, `plugin_card_tests`, the `Plugins` nav arm and content arm)
- Create: `apps/desktop/src/presentation/ui/plugins.rs`
- Modify: `apps/desktop/src/presentation/ui/mod.rs` (add `pub mod plugins;`)
- Modify: `apps/desktop/src/presentation/ui/shell.rs` (`Page` state, render branch)
- Modify: `apps/desktop/src/presentation/ui/sidebar.rs` (row sets the page instead of opening settings)
- Test: `apps/desktop/src/presentation/ui/dialog/lifecycle.rs` (existing `settings_pages_have_labels`)

**Interfaces:**
- Produces: `pub enum Page { Chat, Plugins }` in `shell.rs`; `Shell.page: Page`; `Shell::show_plugins(&mut self, cx: &mut Context<Self>)`.
- Produces: `pub(super) fn plugins_page(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement` in `plugins.rs`, moving the current grid/filter code there.

- [ ] **Step 1: Write the failing test**

In `lifecycle.rs` tests, add:

```rust
#[test]
fn plugins_is_not_a_settings_page() {
    assert!(!SettingsPage::ALL.iter().any(|page| page.label() == "Plugins"));
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p aucteris-desktop plugins_is_not_a_settings_page`
Expected: FAIL (Plugins is still in `SettingsPage::ALL`).

- [ ] **Step 3: Remove Plugins from Settings and add the page**

- `dialog.rs`: delete the `Plugins` variant, its `ALL` entry and `label` arm; delete `PluginsFilter` (move it to `plugins.rs`).
- `settings.rs`: delete every Plugins-specific item listed in Files.
- `plugins.rs`: move `settings_plugins` (renamed `plugins_page`), `skill_card`, `plugins_empty`, `display_name`, `summary`, `PluginsFilter`, `plugin_card_tests` there; render the page with a header title "Plugins", the two filter segments and the section.
- `shell.rs`: add `pub(crate) page: Page` (default `Page::Chat`), initialise it in `Shell::new`; in `render`, when `self.page == Page::Plugins`, put `self.plugins_page(&theme, cx)` in the main pane and skip the right panel; add `show_plugins` that sets `page = Plugins` and notifies.
- `shell.rs::select_chat`: set `self.page = Page::Chat`.
- `sidebar.rs`: the `sidebar-plugins` row calls `this.show_plugins(cx)`; highlight it with `theme.raised` when `self.page == Page::Plugins`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p aucteris-desktop`
Expected: PASS, 80 tests (the Plugins tests moved, none removed).

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/presentation/ui
git commit -m "refactor(desktop): move plugins out of settings into its own page"
```

---

### Task 2: Bank aggregates every harness folder, with search and source filters

**Files:**
- Modify: `apps/desktop/src/infrastructure/skills.rs`
- Modify: `apps/desktop/src/presentation/ui/plugins.rs` (search field, source chips, filtering)
- Modify: `apps/desktop/src/presentation/ui/shell.rs` (`plugins_search: String`, `plugins_source: Option<&'static str>`)
- Test: `apps/desktop/src/infrastructure/skills.rs`, `apps/desktop/src/presentation/ui/plugins.rs`

**Interfaces:**
- Produces: `pub fn discover() -> Vec<Skill>` and `pub fn discover_in(dirs: &[(&'static str, PathBuf)]) -> Vec<Skill>`.
- Produces: `Skill { name: String, description: String, sources: Vec<&'static str>, path: PathBuf }` (`origin` replaced by every source that carries the skill; `path` is the folder holding `SKILL.md`).
- Produces: `pub(crate) fn skill_matches(skill: &Skill, query: &str) -> bool` — case-insensitive on name and description, empty query matches.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_same_skill_from_two_harnesses_is_listed_once_with_both_sources() {
    let root = std::env::temp_dir().join(format!("aucteris-bank-{}", std::process::id()));
    for harness in ["opencode", "codex"] {
        let dir = root.join(harness).join("demo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), "---\nname: demo\ndescription: x\n---\n").unwrap();
    }
    let found = discover_in(&[("OpenCode", root.join("opencode")), ("Codex", root.join("codex"))]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].sources, ["OpenCode", "Codex"]);
    assert_eq!(found[0].path, root.join("opencode").join("demo"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn search_matches_name_or_description_and_ignores_case() {
    let skill = Skill { name: "web-research".into(), description: "Find sources".into(), sources: vec!["Codex"], path: "/b/web-research".into() };
    assert!(skill_matches(&skill, ""));
    assert!(skill_matches(&skill, "WEB"));
    assert!(skill_matches(&skill, "sources"));
    assert!(!skill_matches(&skill, "pdf"));
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p aucteris-desktop the_same_skill_from_two_harnesses_is_listed_once_with_both_sources search_matches_name_or_description_and_ignores_case`
Expected: FAIL (`discover_in` / `skill_matches` do not exist).

- [ ] **Step 3: Implement**

- `Skill.origin` becomes `sources: Vec<&'static str>`; add `path: PathBuf` (the skill folder, set in `parse`).
- `discover()` builds `sources()` in this order: Codex (`~/.codex/skills`), Claude (`~/.claude/skills`), OpenCode (`~/.config/opencode/skills`), Gemini (`~/.gemini/skills`), project `.codex/skills`, `.claude/skills`, `.opencode/skills`, `.gemini/skills`, Aucteris (`<data_dir>/skills`). Only existing folders are included.
- `discover_in(dirs)` deduplicates case-insensitively on name: the first occurrence keeps its `path`, later ones append their source to `sources`.
- `plugins.rs`: a search input bound to `Shell.plugins_search`, a chip row `Tous · Codex · Claude · OpenCode · Gemini · Projet` bound to `Shell.plugins_source`, and the grid filtered by `skill_matches` plus the selected source. Grouping switches from "by source" to a single flat grid sorted by name, since a skill can belong to several sources.
- `skill_matches` lowercases both sides once per call.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p aucteris-desktop`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src
git commit -m "feat(desktop): aggregate skills from every harness with search and source filters"
```

---

### Task 3: Bots own a list of skills

**Files:**
- Modify: `apps/desktop/src/domain/model.rs` (`Bot.skills`, `toggle_skill`)
- Modify: `apps/desktop/src/infrastructure/storage.rs` (`PersistedBot`)
- Modify: `apps/desktop/src/presentation/ui/shell/actions.rs` (`save_bot`)
- Modify: `apps/desktop/src/presentation/ui/dialog.rs` (`BotFormSubmission.skills`)
- Test: `apps/desktop/src/domain/model.rs`

**Interfaces:**
- Produces: `Bot.skills: Vec<String>`; `pub fn toggle_skill(skills: &mut Vec<String>, name: &str) -> bool` returning whether the skill is now attached.

- [ ] **Step 1: Write the failing tests**

In `domain/model.rs`:

```rust
#[test]
fn toggling_a_skill_attaches_then_detaches_it() {
    let mut skills = Vec::new();
    assert!(toggle_skill(&mut skills, "web-research"));
    assert_eq!(skills, ["web-research"]);
    assert!(!toggle_skill(&mut skills, "web-research"));
    assert!(skills.is_empty());
}
```

In `infrastructure/storage.rs` (existing test module): a bot persisted without a `skills` key loads with `skills == []` and survives a save/load round-trip with `skills == ["web-research"]`.

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p aucteris-desktop toggling_a_skill_attaches_then_detaches_it`
Expected: FAIL (`toggle_skill` not found).

- [ ] **Step 3: Implement**

- `model.rs`: `pub fn toggle_skill(...)`; add `pub skills: Vec<String>` to `Bot` after `folder_grants`.
- `storage.rs`: add `#[serde(default)] skills: Vec<String>` to `PersistedBot` and map it both ways.
- `dialog.rs`: add `pub skills: Vec<String>` to `BotFormSubmission`.
- `actions.rs::save_bot`: set `bot.skills = form.skills.clone()` on edit and `skills: form.skills.clone()` on create.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p aucteris-desktop`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src
git commit -m "feat(desktop): store skills on each bot"
```

---

### Task 4: Choose skills in the bot form

**Files:**
- Modify: `apps/desktop/src/presentation/ui/dialog.rs` (`BotForm.skills`, `new`, `from_bot`, `commit_bot_form` submission)
- Modify: `apps/desktop/src/presentation/ui/plugins.rs` (`skill_chips`)
- Modify: `apps/desktop/src/presentation/ui/dialog/bot_form.rs` (picker section after the profile fields)
- Test: `apps/desktop/src/presentation/ui/plugins.rs`

**Interfaces:**
- Consumes: `Shell.skills`, `toggle_skill`.
- Produces: `pub(crate) fn skill_chips(bank: &[Skill], attached: &[String]) -> Vec<(String, bool)>` — bank names in display order with their selected state.
- Produces: `BotForm.skills: Vec<String>` copied into `BotFormSubmission.skills` by `commit_bot_form`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn chips_mark_the_skills_the_bot_already_has() {
    let bank = vec![
        Skill { name: "web-research".into(), description: String::new(), sources: vec!["OpenCode"], path: "/b/web-research".into() },
        Skill { name: "summarize".into(), description: String::new(), sources: vec!["Claude"], path: "/b/summarize".into() },
    ];
    let chips = skill_chips(&bank, &["summarize".to_string()]);
    assert_eq!(chips, vec![("web-research".to_string(), false), ("summarize".to_string(), true)]);
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p aucteris-desktop chips_mark_the_skills_the_bot_already_has`
Expected: FAIL (`skill_chips` not found).

- [ ] **Step 3: Implement**

- `plugins.rs`: add `skill_chips` mapping `bank` to `(skill.name.clone(), attached.iter().any(|name| name == &skill.name))`.
- `BotForm`: add `pub skills: Vec<String>`; `new` starts empty; `from_bot` copies `bot.skills`; `commit_bot_form` (in `lifecycle.rs`) puts `skills: form.skills.clone()` in the `BotFormSubmission`.
- `bot_form.rs`: after the profile fields, a labelled "Skills" section rendering one toggle chip per `skill_chips` entry; clicking a chip calls `toggle_skill(&mut form.skills, &name)` through the existing form-mutation pattern (`cx.listener` + `cx.notify()`).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p aucteris-desktop`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/presentation/ui
git commit -m "feat(desktop): pick skills in the bot form"
```

---

### Task 5: Edit skills from the bot panel

**Files:**
- Modify: `apps/desktop/src/presentation/ui/action.rs` (`ToggleBotSkill { bot: u32, skill: String }`)
- Modify: `apps/desktop/src/presentation/ui/shell/actions.rs` (dispatch arm)
- Modify: `apps/desktop/src/presentation/ui/bot_panel.rs` (Skills section)
- Test: `apps/desktop/src/domain/model.rs` (`toggle_skill`, already covered)

**Interfaces:**
- Consumes: `toggle_skill`, `Shell.skills`.

- [ ] **Step 1: Add the action and its arm**

`UiAction::ToggleBotSkill { bot, skill }` → `if let Some(bot) = self.workspace.bot_mut(bot) { model::toggle_skill(&mut bot.skills, &skill); }` then persist and notify.

- [ ] **Step 2: Render the section**

In `bot_panel.rs`, after the profile rows: a "Skills" section listing `bot.skills` with a remove `icon_button` per row, then the not-yet-attached bank skills from `skill_chips(bank, &bot.skills)` as `widgets::segment` chips dispatching `ToggleBotSkill`. When `bot.skills` is empty, a one-line hint: "Aucun skill attaché — choisis-en un ci-dessous."

- [ ] **Step 3: Run tests to verify they pass**

Run: `cargo test -p aucteris-desktop`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/presentation/ui
git commit -m "feat(desktop): attach and remove bot skills from the panel"
```

---

### Task 6: Skills reach the prompt

**Files:**
- Modify: `apps/desktop/src/application/engine.rs` (`compose_prompt`, call site)
- Modify: `apps/desktop/src/application/engine.rs` (`BotRunConfig.skills: Vec<String>`)
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs` (fill the config from the bot)
- Test: `apps/desktop/src/application/engine.rs`

**Interfaces:**
- Produces: `fn compose_prompt(name, role, personality, response_style, working_method, instructions, skills: &[String], prompt) -> String`.
- Produces: `BotRunConfig.skills`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn the_prompt_names_the_attached_skills_and_where_to_read_them() {
    let prompt = compose_prompt("ada", "Research", "", "", "", "", &["web-research".into()], "hi");
    assert!(prompt.contains("web-research"));
    assert!(prompt.contains(".aucteris/skills/web-research/SKILL.md"));
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p aucteris-desktop the_prompt_names_the_attached_skills_and_where_to_read_them`
Expected: FAIL (arity mismatch).

- [ ] **Step 3: Implement**

- `compose_prompt` appends, when `skills` is non-empty:

```text
Skills available (read the SKILL.md before using one):
- web-research: .aucteris/skills/web-research/SKILL.md
```

- `BotRunConfig` gains `skills`; `run.rs` passes `bot.skills.clone()`; the call site passes `&run_config.skills`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p aucteris-desktop`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src
git commit -m "feat(desktop): name the bot's skills in its prompt"
```

---

### Task 7: Copy attached skills into the workspace

**Files:**
- Modify: `apps/desktop/src/infrastructure/skills.rs` (`materialize`)
- Modify: `apps/desktop/src/application/engine.rs` (call before the session starts)
- Test: `apps/desktop/src/infrastructure/skills.rs`

**Interfaces:**
- Produces: `pub fn materialize(bank: &[Skill], names: &[String], workspace: &Path) -> std::io::Result<()>` writing `<workspace>/.aucteris/skills/<name>/`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn materialize_copies_attached_skills_and_skips_missing_ones() {
    let root = std::env::temp_dir().join(format!("aucteris-materialize-{}", std::process::id()));
    let source = root.join("bank").join("demo");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
    let bank = vec![Skill { name: "demo".into(), description: String::new(), sources: vec!["Test"], path: source.clone() }];
    let workspace = root.join("workspace");
    materialize(&bank, &["demo".into(), "gone".into()], &workspace).unwrap();
    assert!(workspace.join(".aucteris/skills/demo/SKILL.md").is_file());
    assert!(!workspace.join(".aucteris/skills/gone").exists());
    // A second run must not wipe an up-to-date copy.
    let sentinel = workspace.join(".aucteris/skills/demo/sentinel");
    std::fs::write(&sentinel, "keep").unwrap();
    materialize(&bank, &["demo".into()], &workspace).unwrap();
    assert!(sentinel.is_file());
    std::fs::remove_dir_all(&root).unwrap();
}
```

This requires `Skill.path` (the source folder), produced by Task 2.

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p aucteris-desktop materialize_copies_attached_skills_and_skips_missing_ones`
Expected: FAIL (`materialize` not found).

- [ ] **Step 3: Implement**

- `materialize` removes and re-copies `<workspace>/.aucteris/skills/<name>` when the destination is missing or older than the source `SKILL.md`; unknown names are skipped silently.
- `engine.rs`: after the workspace is created and before the session starts, `let _ = skills::materialize(&self.skills, &bot.skills, &workspace);` — a copy failure is logged with `eprintln!`, never propagated.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p aucteris-desktop`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src
git commit -m "feat(desktop): copy a bot's skills into its workspace before each run"
```

---

## Follow-ups (not in this plan)

- Setup interview proposes 2–3 skills from the bank based on the bot's role, and the approval card saves them with the profile.
- "Importer dans la banque" on the Plugins page (copy a harness skill into `<data_dir>/skills`).
- Native per-runtime skill directories once the prompt path is proven.
