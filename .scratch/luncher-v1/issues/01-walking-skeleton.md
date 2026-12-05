# 01: Walking skeleton

Status: ready-for-agent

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
