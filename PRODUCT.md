# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- Inferred from the repository: people who create and run local agent bots using installed CLI harnesses.

## Product Purpose

- Inferred from the repository: Octelis is a local-first Rust application for configuring agent bots and running them through installed harnesses. Success means bots can be configured locally and execute tasks while the user can inspect their work and permissions.

## Positioning

- Inferred from the repository: the desktop app and mission CLI share one reusable execution engine; there is no hosted Octelis model API or separate backend service.

## Operating Context

- Inferred from the repository: bot profiles, chats, and app data are stored locally; bots run in private workspaces through locally installed agent CLIs.

## Capabilities and Constraints

- The user-requested Skills v1 discovers skills from Codex, Claude, OpenCode, Gemini, project skill folders, and the Aucteris/Octelis data directory.
- Skills added to the app are copied into the app-owned skills directory. Source skills are never modified.
- Bots may use only skills installed in the app-owned directory; selected skills are copied into each bot workspace before a run and referenced in the prompt.
- Connectors and role-based skill recommendations are outside Skills v1.
- The repository uses a Rust 2024 Cargo workspace and a native GPUI desktop application. The platform value above follows the design skill's supported vocabulary; it is not a claim that this interface is a web app.

## Evidence on Hand

- `README.md` and `ARCHITECTURE.md` describe the local-first Octelis application and native desktop stack.
- The current code already has a preliminary skills scanner and a Plugins settings view.

## Product Principles

- Keep execution and data local-first.
- Make runtime capabilities explicit rather than implied.
- Preserve user-owned source files; app actions operate on app-owned copies.
- Treat skill text as instructions for bots, not as permission to expand their access.
