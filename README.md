# Luncher

A desktop app that helps the team decide where to eat for lunch.

Each day, anyone can start a **Lunch**. Team members join as **Attendees**, and their dietary **Restrictions** filter the nominated **Places** down to **Candidates**. Attendees then approve every Candidate they'd be happy with, and the most-approved Place wins when voting closes before the **Departure time**.

## Docs

- [GLOSSARY.md](./GLOSSARY.md): the domain language. Use these terms in code, tickets and conversation.
- [docs/adr/](./docs/adr/): architecture decision records
  - [0001 Desktop tray app built with Tauri](./docs/adr/0001-desktop-tray-app-with-tauri.md)
  - [0002 Third-party BaaS with manually created accounts](./docs/adr/0002-third-party-baas-with-manually-created-accounts.md) (backend vendor superseded by 0003)
  - [0003 Rust monolith on Cloudflare in a Cargo workspace](./docs/adr/0003-rust-monolith-on-cloudflare.md)

## Development

Needs Rust (pinned in `rust-toolchain.toml`), Node 22+ and Bun. Run `npm ci` once. The Wrangler build command installs `worker-build` into `~/.cargo/bin`, which must be on `PATH`.

- `cargo test --workspace`: all native tests.
- `npm run smoke`: builds the Worker, applies D1 migrations to a fresh local D1, starts `wrangler dev` and checks the health route.
- Server: in `crates/server`, run `npx wrangler d1 migrations apply DB --local`, then `npx wrangler dev` (port 8787).
- Tray app frontend (React, shadcn/ui) lives in `crates/app/ui`. Run `bun install` there once, then `bun run dev` (port 3000) before you start the app.
- Tray app: `cargo run -p luncher-app` loads the frontend from the dev server. `cargo build --release -p luncher-app --features custom-protocol` embeds `crates/app/ui/dist` instead (run `bun run build` first); a release build without the feature fails. `LUNCHER_SERVER_URL` changes the server address (default `http://127.0.0.1:8787`). Each start of a `custom-protocol` build registers Luncher to start at login; dev builds do not. A login item left by an older dev build still points at `target/debug`: run a `custom-protocol` build once, or remove Luncher in System Settings > General > Login Items.

## Before real data goes in

ADR 0003 stores team members' dietary Restrictions with an outside vendor (Cloudflare). Get sign-off from the data-policy owner first.
