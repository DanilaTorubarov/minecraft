# CLAUDE.md

Guidance for Claude Code in this repository. `AGENTS.md` is the full source of truth for architecture, API semantics, security invariants and traps; read it before backend or plugin work.

## Source-of-truth docs

- `AGENTS.md`: architecture, API contract, conventions, traps, git workflow. Authoritative.
- `DESIGN.md` and `.impeccable/design.json` (plus `.impeccable/design-full.md`): the Oasis Aero visual system (Light/Dark Aero glass, semantic tokens, motion, responsive rules). Authoritative for anything visual. Do not overwrite `design.json` or `design-full.md`.
- `PRODUCT.md`: product intent. Never show a number the server does not know.
- `STATE.md`: dated checkpoint and open work. Re-check against the live code before trusting it.
- `ECONOMY.md`: coin economy, quests, minigame and casino pool rules.
- `README.md` / `README.ru.md`: operator guide (setup, every command, knobs, bots, backups).

## Project layout

- Backend: Rust (edition 2024) Axum API in `src/` (`main.rs` is startup and routes, one file per area next to it, tests in `src/tests/`), migrations in `migrations/`. Runtime sqlx queries, no compile-time DB dependency.
- Frontend: React 19 + Vite 8 desktop panel in `frontend/`.
- Minecraft: Velocity proxy and Purpur server, with the `LinkBridge` Java plugin in `plugin/` (one class per area).
- Bots: Discord in `bot/`, Telegram in `tg-bot/`.
- Everything runs in Docker Compose. Postgres is reachable only on the Compose network.

## Build and check commands

- Backend compile check (the arbiter for Rust, needs no database): `cargo check --tests`
- Backend tests (hit real Postgres, must run in Compose): `docker compose --env-file .env.docker run --rm tests`
- Frontend: `cd frontend && npm run build && npm run lint && npm test`
- Minecraft link plugin: `./scripts/build-plugin.sh` (Gradle in a container, installs the jar into `mc/purpur/plugins/`)
- Run the stack: `docker compose --env-file .env.docker up --build -d` (served at `https://localhost`)

## Git workflow (strict)

- Never commit or push directly to `main`.
- For every feature, fix or task, create and switch to a descriptive topic branch first (for example `feat/<name>`, `fix/<name>`, `docs/<name>`).
- Commit locally on that branch.
- Do not `git push` or `git merge` unless the user explicitly asks for that push or merge in the current conversation. Never do either automatically.
- Never commit secrets: `.env*` files other than `.env.docker.example`, `mc/`, `compose.override.yaml`, or any key or token.

## Working rules

- Do not run `docker compose down -v`. It deletes the `pgdata` volume.
- Do not edit an applied migration. Add a new numbered file in `migrations/`.
- Frontend API calls use relative `/api/...` paths. There is no Vite dev proxy, so test against the Compose stack.
- Use the semantic tokens in `frontend/src/index.css`. Never add un-themed hex colors that break Dark Aero.
- Verify any claim about backend behaviour with `cargo check --tests`, not by assumption.
