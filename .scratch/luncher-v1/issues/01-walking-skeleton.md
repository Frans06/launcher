# 01: Walking skeleton

Status: ready-for-agent
Closed: 2026-12-06

**What to build:** A Cargo workspace with the crates `core`, `api`, `server`, `app` and `admin` (ADR 0003). The `server` Worker runs in `wrangler dev` with a local D1 and answers a health route. The Tauri tray app starts at login, lives in the tray, opens its window from the tray icon and shows whether the server is reachable. `core` builds for native and `wasm32`. The `app` frontend is generated with `bunx create-tauri-ui@latest` (Vite + React, TypeScript, Tailwind, shadcn/ui) and shows the server status that the Rust side gets through a Tauri `invoke`. CI runs `cargo test --workspace` and builds `server` for `wasm32`. The `server` application layer takes its ports (`Clock`, `IdGen`, …) by injection from the start.

**Seams:** `server` application layer; Cloudflare smoke test.

- [ ] `cargo test --workspace` passes on a clean checkout.
- [ ] `server` builds for `wasm32-unknown-unknown` and runs in `wrangler dev` with a local D1 and D1 migrations.
- [ ] The health route answers through the application layer with an injected fake `Clock` in a native test.
- [ ] The smoke test starts `wrangler dev` and gets a health response.
- [ ] The tray app starts at login, shows a tray icon, opens its window from the icon and shows the server status.
- [ ] The `app` frontend is scaffolded with `create-tauri-ui` (Vite + React adapter) and uses a shadcn/ui component for the status.
- [ ] CI runs the tests and the `wasm32` build.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- 2026-12-05: The `create-tauri-ui` frontend ships a debug panel (needs `tauri-plugin-log`) and an external-link guard (needs `tauri-plugin-opener`). Decision: drop both from the frontend (CLI `remove debug-panel`, delete the guard) and keep the Rust side of `app` unchanged. Reason: the Rust side stays as it is, and the status window has no external links yet.
- 2026-12-05: Review decisions (code review of 15ec9cb..82ab531):
  - S1/SP1: the `app` crate's `check_server` with a fake `ApiClient` is a confirmed test seam; `server_status` gets its `ApiClient` by injection (superseded in form: see the SP1 note below, a boxed `dyn ApiClient` in managed state). Reason: the spec says the `app` crate injects its `ApiClient`.
  - SP2: keep the CI `app` job (frontend typecheck, lint, build, and the release build with `ui/dist` embedded) as an accepted addition. Reason: it is what catches a broken `frontendDist`.
  - S4: keep the hand-written `ServerStatus` TS type until more commands exist; generate types then. S5: keep `src/lib/utils.ts`, which the shadcn CLI's `utils` alias points at.
  - A4: the smoke test checks D1 data through the Worker from ticket 02, when the first route reads `env.DB`. Until then the binding name is not checked through the Worker.
- 2026-12-05: SP1 is done with a boxed `dyn ApiClient` in Tauri managed state, not with a generic command: Tauri's `generate_handler!` rejects generic arguments. This is the reviewer's second option, "store a boxed client in managed state".
- 2026-12-05: Follow-up review fixes: only `custom-protocol` (embedded) builds register the login item, and a registration error does not stop the app (A5, SP3). The window drops a status answer older than the one it shows (A6).
- 2026-12-05: Round 3 review decisions:
  - S8: no test for the status hook's out-of-order drop rule. Reason: the spec says the React frontend has no automated tests in v1. A throwaway QA harness passed 6 of 6 ordering cases.
  - S9: no automated test for the login item registration branch (dev builds skip it; an error does not stop startup). Reason: manual QA covers autostart (scenario N4: start an embedded release build, check that `~/Library/LaunchAgents/Luncher.plist` names it, check that a dev run leaves it unchanged, and check that a read-only plist still lets the app start).
  - SP4, A7: fixed in d58cfed (README note on clearing a stale dev login item; the comment says registration errors go to stderr).
- 2026-12-05: Manual QA on macOS by the user, all passed: S17 (the window gets the server status through `invoke`), S21 (starts at login), S22 (tray icon, menu, close hides the window), S23 (live Reachable/Unreachable), N1 (polls only while the window is visible), N2 (focus refreshes), N3 ('d' does not toggle the theme), N4 (the login item points at the current binary). CI run 47522503738 on PR #1 passed all three jobs.
- 2026-12-06: Closed. PR #1 merged into `main` (6c76a17).
