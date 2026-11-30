# Skills — spec v1

## Goal

Make skills discoverable across local agent harnesses, safely importable into Octelis, removable from the app-owned catalog, inspectable, and assignable to bots. This spec supersedes the 2026-11-29 read-only plugin bank decisions where they conflict.

## User flow

The top-level **Skills** page has two tabs and a search field:

1. **Skills installés** lists only `<data_dir>/skills`, the app-owned directory bots can use.
2. **Vos skills** lists Codex, Claude, OpenCode, Gemini, and project-local skill folders. Source chips are `Tous · Codex · Claude · OpenCode · Gemini · Projet`.

No connectors tab or role-based skill interview in v1.

Both tabs use the same row/card: harness mark(s), skill name, a one-line-clamped frontmatter description, and a metadata line. Skills with the same case-insensitive name are one row with up to three overlapping source marks.

- In **Vos skills**, metadata is `Skill · Codex, Claude` (the installed/Aucteris copy is not counted as an external source).
- In **Skills installés**, metadata is `Skill · copié de Claude` when imported, or `Skill · Aucteris` for a user-created app-owned skill.
- Clicking a row opens a detail panel showing the complete `SKILL.md` read-only.
- **Vos skills** action: `Ajouter`, `Ajouté`, or `Mettre à jour`, based on presence and SHA-256 content hashes. `Ajouter` copies the skill directory; it never edits the original. `Mettre à jour` replaces the app-owned copy with the chosen source. If the same skill exists in multiple sources, the displayed source list is aggregated and the import/update action uses the selected source, defaulting to the first available source in stable source order.
- **Skills installés** action: `Retirer`, with confirmation before deleting the app-owned copy.
- Refresh the displayed state after every successful action. Batch add is deferred.

## Discovery and storage

Scan these roots in stable order, omitting roots that do not exist:

- `~/.codex/skills`
- `~/.claude/skills`
- `~/.config/opencode/skills`
- `~/.gemini/skills`
- current project `.codex/skills`, `.claude/skills`, `.opencode/skills`, `.gemini/skills`
- `<data_dir>/skills`

A skill is a directory containing `SKILL.md` with YAML frontmatter `name` and `description` (name may fall back to the folder name as current behavior does). Group duplicates case-insensitively by name and retain all source paths. Read/hash complete skill directory content deterministically, not just the frontmatter file, so changes to any copied file can trigger `Mettre à jour`.

`skill_add(name, source)` copies the selected source directory to `<data_dir>/skills/<name>`, never mutating any scanned source. Use canonical/validated child paths and reject path traversal or symlink escapes. Keep app ownership/source and content hash metadata alongside the copied skill. `skill_remove(name)` only removes a validated app-owned directory. Missing/invalid source entries must not crash the scan. Test with an injected root list and fake HOME/data directory.

## Bot behavior

`Bot.skills: Vec<String>` stores installed skill names only; old persisted bots deserialize with an empty vector. Forms and bot-panel editing offer only app-installed skills. Before each bot run, copy selected skills into `<workspace>/.aucteris/skills/`, refresh copies when content differs, and skip missing skill names rather than failing the run. The composed prompt names each selected skill and its workspace `SKILL.md` path.

## Marks and licensing

Use simplified, self-authored harness monograms, not copied official logos, unless a matching asset's license has been verified. Assets live under `apps/desktop/assets/icons/harness/{codex,claude,opencode,gemini,project}.svg`; missing assets fall back to a colored monogram.

## Out of scope

- Connector marketplace/integrations.
- Bulk select or `Tout ajouter` (defer unless measured volume justifies it).
- Skill recommendations during the bot-role interview.
- Editing source skills or editing imported skill content in the app.
