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

Quick start (needs [just](https://github.com/casey/just)):

```sh
just setup   # check tools, install dependencies, create .dev.vars and the local D1
just seed    # create dev@example.test and print its password
just dev     # start the Worker (8787), the frontend (3000) and the tray app
```

Run `just` to list all commands. The manual steps follow.

Needs Rust (pinned in `rust-toolchain.toml`), Node 22+ and Bun. Run `npm ci` once. The Wrangler build command installs `worker-build` into `~/.cargo/bin`, which must be on `PATH`.

- `cargo test --workspace`: all native tests.
- `npm run smoke`: builds the Worker, applies D1 migrations to a fresh local D1, creates accounts with the admin CLI, starts `wrangler dev` and checks health, sign-in, `/v1/me`, that Restrictions, Places and Nominations persist in D1, and that starting a Lunch runs in its Durable Object and reaches a connected WebSocket.
- Server: in `crates/server`, create `.dev.vars` (git-ignored) holding `SESSION_SECRET=` followed by the output of `openssl rand -hex 32`. Then run `npx wrangler d1 migrations apply DB --local` and `npx wrangler dev` (port 8787). Without a `SESSION_SECRET` of at least 32 bytes, sign-in and every protected route answer 500; `/health` still answers.
- Tray app frontend (React, shadcn/ui) lives in `crates/app/ui`. Run `bun install` there once, then `bun run dev` (port 3000) before you start the app.
- Tray app: `cargo run -p luncher-app` loads the frontend from the dev server. `cargo build --release -p luncher-app --features custom-protocol` embeds `crates/app/ui/dist` instead (run `bun run build` first); a release build without the feature fails. `LUNCHER_SERVER_URL` changes the server address (default `http://127.0.0.1:8787`). Each start of a `custom-protocol` build registers Luncher to start at login; dev builds do not. A login item left by an older dev build still points at `target/debug`: run a `custom-protocol` build once, or remove Luncher in System Settings > General > Login Items.

## Accounts

There is no sign-up. An admin manages accounts with the admin CLI, which writes D1 through the repository's Wrangler (run `npm ci` first):

```sh
cargo run -p luncher-admin -- create --name Ada --email ada@example.test --local
cargo run -p luncher-admin -- reset-password --email ada@example.test --local
cargo run -p luncher-admin -- remove --email ada@example.test --local
```

`create` and `reset-password` print a generated password once; pass it to the member in private. `--local` changes the database `wrangler dev` uses (add `--persist-to <dir>` if you started it with one). `--remote` changes the deployed database with your Cloudflare login. A removed account, or a password reset, ends that member's sessions at their next request.

In production, set the session key once with `npx wrangler secret put SESSION_SECRET` in `crates/server`, using `openssl rand -hex 32`. Changing it signs every member out.

The app keeps the session in the OS keychain (service `com.gadventures.luncher`), so a member signs in once per laptop. Sign out removes it from the keychain.

## Today's Lunch

Any signed-in member starts today's Lunch from the Lunch tab with a Format (eat out or order in) and a Departure time; a second start on the same day is refused. Members join as Attendees, set their own Time limit and see who is coming. Any member changes the Format until the first Vote locks it.

"Today" is the laptop's local date: the app sends it with every Lunch request, so all team members need the same time zone. Each day's Lunch runs in its own Durable Object (`LunchRoom`, binding `LUNCH`), which applies that day's commands one at a time and sends `lunch_started` and `lunch_changed` to every app connected to `GET /v1/lunches/{date}/events` (a WebSocket that needs the `Authorization` header). The app shows an OS notification when someone else starts the Lunch.

The Lunch tab shows the ballot (`GET /v1/lunches/{date}/ballot`). Candidates are the open Nominations whose Place serves every Attendee's Restrictions and has a Service for the Format (eat out: dine-in; order in: delivery or takeaway). When no Nomination qualifies, the ballot uses the Recent winners: the most recent distinct eligible Places that won a Lunch (Settings `recent_winners_count`, default 5). A Candidate that cannot get an Attendee back by their Time limit is flagged and ranks after the others; it stays votable. The Walk time filter (`?max_walk_minutes=N`) changes only your view. The ballot reloads on every Lunch event, so it changes for everyone when an Attendee joins.

## Places and Restrictions

Any signed-in member adds and edits Places (name, one-way Walk time of at most 120 minutes, at least one Service, and the Restrictions it serves) and adds Restrictions to the shared list. Each member chooses only their own Restrictions. A Place serves only the Restrictions marked on it; a Restriction added later counts as not served until someone marks it. Restrictions cannot be renamed or removed yet.

A member nominates a Place from the Nominations tab. A Nomination is not tied to a day: it stays open, and on the ballot of each eligible Lunch, until its Place wins a Lunch or the nominator withdraws it. Only the nominator can withdraw it, and a member has at most one open Nomination of a Place.

After pulling new migrations, apply them to your local D1 with `npx wrangler d1 migrations apply DB --local` in `crates/server`.

## Before real data goes in

ADR 0003 stores team members' dietary Restrictions with an outside vendor (Cloudflare). Get sign-off from the data-policy owner first.
