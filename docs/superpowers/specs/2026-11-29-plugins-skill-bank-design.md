# Plugins & skill bank — design

## Intent

Give every bot a way to be *specialized* by skills. A skill is a folder with a
`SKILL.md` (frontmatter `name` + `description`, body = instructions). The person
browses the skills available on the machine on a dedicated **Plugins** page, and
attaches the ones a bot needs (a researcher bot gets research skills). Attached
skills are part of the bot's prompt and readable from its workspace, so the
specialization holds for every runtime the app supports.

## Why now

Bots currently differ only by a text profile (personality, style, method,
instructions). Nothing lets a bot carry reusable, task-specific know-how, and
the first Plugins draft was a Settings page that listed only OpenCode's skills.
Both are wrong for the goal.

## Goals

- Plugins is a top-level page of the shell, not a Settings page.
- The bank lists every skill found on the machine, whatever harness installed
  it (OpenCode, Claude, project-local), with its source visible.
- A bot owns a list of skill names; the list is editable at creation (after the
  personality fields) and later from the bot panel.
- At run time the attached skills are copied into the bot's private workspace
  and named in the prompt, so any runtime can use them.
- Connectors stay a visible but empty filter.

## Non-goals

- Installing or editing skills from the app (the bank is read-only).
- The setup interview proposing skills by role. Phase 2.
- Native per-runtime skill loading (`.claude/skills`, `.opencode/skills` in the
  workspace). Phase 2 if the prompt path proves insufficient.

## Constraints

- Bots run sandboxed on their private workspace: a skill file outside that
  workspace is unreadable by the agent, so skills must be copied in.
- The bank must not be tied to one harness: the app ships nine runtimes and the
  person uses several.
- Existing bots have no skills: the field must deserialize as empty.

## Approaches considered

1. **Prompt + workspace copy (chosen).** Store names on the bot; before each run
   copy the selected skill folders into `<workspace>/.aucteris/skills/` and list
   them in the prompt. Runtime-agnostic, no per-CLI code.
2. **Native runtime directories.** Link skills into `.claude/skills` or
   `.opencode/skills` in the workspace so the CLI loads them itself. More
   faithful, but a mapping per runtime and unverified for seven of the nine.
3. **Prompt only.** List names/descriptions without copying. Cheapest, but the
   agent cannot read the instructions, so the skill is a label, not a skill.

## Decisions

- Approach 1.
- The bank aggregates read-only sources: `~/.config/opencode/skills`,
  `~/.claude/skills`, `~/.codex/skills`, `~/.gemini/skills`, the project-local
  `.opencode/skills`, `.claude/skills`, `.codex/skills`, `.gemini/skills`, and
  `<data_dir>/skills` for skills the person drops in themselves. A skill with
  the same name in several harnesses is one entry that lists all its sources.
- A harness without a `SKILL.md` format (Cursor rules, Codex prompts) is out of
  scope: the bank only shows what can be copied and read as a skill.
- The Plugins page has two top-level filters: `Connecteurs` (empty state) and
  `Vos skills` (the bank), plus a search field and one chip per source to narrow
  the bank. On this machine the bank holds ~190 entries before deduplication, so
  search and source filters are required, not decoration.
- `Bot.skills: Vec<String>` holds skill names. Names, not paths: a skill can be
  reinstalled elsewhere without breaking the bot.
- A missing skill at run time is skipped, never a run failure.

## Left to the builder

- Card layout details, the picker's exact placement inside the form, and the
  copy strategy (copy only when the source is newer).
