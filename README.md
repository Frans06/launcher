# Luncher

A desktop app that helps the team decide where to eat for lunch.

Each day, anyone can start a **Lunch**. Team members join as **Attendees**, and their dietary **Restrictions** filter the nominated **Places** down to **Candidates**. Attendees then approve every Candidate they'd be happy with, and the most-approved Place wins when voting closes before the **Departure time**.

## Docs

- [GLOSSARY.md](./GLOSSARY.md): the domain language. Use these terms in code, tickets and conversation.
- [docs/adr/](./docs/adr/): architecture decision records
  - [0001 Desktop tray app built with Tauri](./docs/adr/0001-desktop-tray-app-with-tauri.md)
  - [0002 Third-party BaaS with manually created accounts](./docs/adr/0002-third-party-baas-with-manually-created-accounts.md) (backend vendor superseded by 0003)
  - [0003 Rust monolith on Cloudflare in a Cargo workspace](./docs/adr/0003-rust-monolith-on-cloudflare.md)
- [docs/qa/manual-checklist.md](./docs/qa/manual-checklist.md): manual QA of the installers on each OS

## Development

Quick start (needs [just](https://github.com/casey/just)):

```sh
just setup   # check tools, install dependencies, create .dev.vars and the local D1
just seed    # create dev@example.test and print its password
just dev     # start the Worker (8787), the frontend (3000) and the tray app
```

Other commands:

```sh
just test      # all native tests
just smoke     # the Cloudflare smoke test
just ui-check  # frontend typecheck, lint, tests and build
just ui-test   # frontend tests in watch mode
just check     # every check CI runs; run it before you push
just bundle    # ad-hoc signed installers for this OS in target/release/bundle
just bundle https://luncher.example.test  # the same, for another server
just signing-identity                     # once: a self-signed "Luncher Local" identity (macOS)
just bundle http://127.0.0.1:8787 "Luncher Local"  # installers signed with it
just admin create --name Ada --email ada@example.test
```

Run `just` to list all commands. The manual steps follow.

Needs Rust (pinned in `rust-toolchain.toml`), Node 22+ and Bun. Run `npm ci` once. The Wrangler build command installs `worker-build` into `~/.cargo/bin`, which must be on `PATH`.

- `cargo test --workspace`: all native tests.
- `npm run smoke`: builds the Worker, applies D1 migrations to a fresh local D1, creates accounts with the admin CLI, starts `wrangler dev` and checks health, sign-in, that sign-in attempts over the rate limit answer 429, `/v1/me`, that Restrictions, Places (with their locations) and Nominations persist in D1, that `/v1/map-config` gives the Worker's Google Maps settings and the office location (the default office, then what the admin CLI sets), that starting a Lunch runs in its Durable Object and reaches a connected WebSocket, that the ballot filters by Walk time, that eight concurrent Votes all count, and that the voting-close alarm sends the Result, closes the winner's Nomination and records the Visit.
- Server: in `crates/server`, create `.dev.vars` (git-ignored) holding `SESSION_SECRET=` followed by the output of `openssl rand -hex 32`. Then run `npx wrangler d1 migrations apply DB --local` and `npx wrangler dev` (port 8787). Without a `SESSION_SECRET` of at least 32 bytes, sign-in and every protected route answer 500; `/health` still answers.
- Tray app frontend (React, shadcn/ui) lives in `crates/app/ui`. Run `bun install` there once, then `bun run dev` (port 3000) before you start the app. `bun run test` runs its Vitest tests: they render the whole window against an in-memory stand-in for the Tauri commands and events (`src/test/fake-tauri.ts`).
- Tray app: `cargo run -p luncher-app` loads the frontend from the dev server. `cargo build --release -p luncher-app --features custom-protocol` embeds `crates/app/ui/dist` instead (run `bun run build` first); a release build without the feature fails. `LUNCHER_SERVER_URL` in the environment changes the server address. Its default is `LUNCHER_SERVER_URL` at build time, else `http://127.0.0.1:8787`. Each start of a `custom-protocol` build registers Luncher to start at login; dev builds do not. A login start passes `--hidden` and stays in the tray (on macOS, the menu bar; a crowded menu bar can hide the icon behind the notch). A start by hand, or opening the app again while it runs, shows the window. A login item left by an older dev build still points at `target/debug`: run a `custom-protocol` build once, or remove Luncher in System Settings > General > Login Items.

## Accounts

There is no sign-up. An admin manages accounts with the admin CLI, which writes D1 through the repository's Wrangler (run `npm ci` first):

```sh
cargo run -p luncher-admin -- create --name Ada --email ada@example.test --local
cargo run -p luncher-admin -- reset-password --email ada@example.test --local
cargo run -p luncher-admin -- remove --email ada@example.test --local
cargo run -p luncher-admin -- set-office --lat 43.6448 --lng -79.3965 --local
cargo run -p luncher-admin -- clear-office --local
```

`create` and `reset-password` print a generated password once; pass it to the member in private. `--local` changes the database `wrangler dev` uses (add `--persist-to <dir>` if you started it with one). `--remote` changes the deployed database with your Cloudflare login. A removed account, or a password reset, ends that member's sessions at their next request. `set-office` sets the office pin on the map (latitude -90 to 90, longitude -180 to 180, in degrees) and `clear-office` removes it; no HTTP route changes the office location. A database that has no office when migration 0009 runs gets the default office, 19 Charlotte St, Toronto (43.6465784, -79.3938846); an office cleared after that stays cleared.

Sign-in is rate limited before any password check: 5 attempts per minute for one client IP and email, and 20 per minute for one client IP (the `SIGN_IN_EMAIL_LIMIT` and `SIGN_IN_IP_LIMIT` bindings in `crates/server/wrangler.toml`). An attempt over a limit answers 429 (`rate_limited`), and the app says to try again later. The counts are per Cloudflare location and approximate. `wrangler dev` applies the same limits.

In production, set the session key once with `npx wrangler secret put SESSION_SECRET` in `crates/server`, using `openssl rand -hex 32`. Changing it signs every member out.

The app keeps the session in the OS keychain (service `com.gadventures.luncher`), so a member signs in once per laptop. Sign out removes it from the keychain.

## Today's Lunch

Any signed-in member starts today's Lunch from the Lunch tab with a Format (eat out or order in) and a Departure time; a second start on the same day is refused. Members join as Attendees, set their own Time limit and see who is coming. Any member changes the Format until the first Vote locks it.

"Today" is the laptop's local date: the app sends it with every Lunch request, so all team members need the same time zone. Each day's Lunch runs in its own Durable Object (`LunchRoom`, binding `LUNCH`), which applies that day's commands one at a time and sends `lunch_started` and `lunch_changed` to every app connected to `GET /v1/lunches/{date}/events` (a WebSocket that needs the `Authorization` header). The app shows an OS notification when someone else starts the Lunch.

The app keeps this WebSocket open while a member is signed in. It pings the server after 30 s of silence and reconnects after 60 s without an answer, after the computer wakes from sleep, or when the day changes. After each reconnect the Lunch tab reloads today's Lunch, so it shows what changed while the app was offline.

The Lunch tab shows the ballot (`GET /v1/lunches/{date}/ballot`). Candidates are the open Nominations whose Place serves every Attendee's Restrictions and has a Service for the Format (eat out: dine-in; order in: delivery or takeaway). When no Nomination qualifies, the ballot uses the Recent winners: the most recent distinct eligible Places that won a Lunch (Settings `recent_winners_count`, default 5). A Candidate that cannot get an Attendee back by their Time limit is flagged and ranks after the others; it stays votable. The Walk time filter (`?max_walk_minutes=N`) changes only your view. The ballot reloads on every Lunch event, so it changes for everyone when an Attendee joins.

## Voting and the Result

An Attendee ticks every Candidate they are happy with; each tick sends their whole Vote (`cast_vote`), which replaces the earlier one. A member's first Vote makes them an Attendee and locks the Format. Each Candidate shows its approval count, live for every connected app. Approvals of a Place that stops being a Candidate (a new Attendee's Restriction, a withdrawn Nomination, a Place edit) stay stored but do not count; they count again if the Place comes back. The Walk time filter does not change the counts.

Voting closes 10 minutes before the Departure time (Settings `voting_close_lead_minutes`); the Lunch tab shows when. A start whose voting would already be closed (a Departure time 10 minutes away or less) is refused with 400. The Lunch's Durable Object sets an alarm for that time, so voting closes even when no app is running. The alarm tallies the ballot: the Candidate with the most approvals wins; a tie goes to the Place with the oldest last Visit (never visited counts as oldest), then to the first name in alphabetical order. No votes, or no approvals, gives no winner. A win closes the Place's open Nominations and records a Visit, which feeds the Recent winners. Every connected app gets a `result` event and an OS notification ("We go to …" or "No winner today"). After close, every command and the ballot answer 409, and the Lunch tab shows only the Result.

## Places and Restrictions

Any signed-in member adds and edits Places (name, one-way Walk time of at most 120 minutes, at least one Service, and the Restrictions it serves) and adds Restrictions to the shared list. Each member chooses only their own Restrictions. A Place serves only the Restrictions marked on it; a Restriction added later counts as not served until someone marks it. Restrictions cannot be renamed or removed yet.

A member nominates a Place from the Nominations tab. A Nomination is not tied to a day: it stays open, and on the ballot of each eligible Lunch, until its Place wins a Lunch or the nominator withdraws it. Only the nominator can withdraw it, and a member has at most one open Nomination of a Place.

After pulling new migrations, apply them to your local D1 with `npx wrangler d1 migrations apply DB --local` in `crates/server`.

## Map

The Places screen, the Place form and the Lunch tab (**Show map**) show a Google map: a blue pin for the office, a red pin for each Place with a location, and an amber pin for a flagged Candidate. Clicking a pin shows the Place's name, Walk time and Services. In the Place form a click on the map sets the location and **Clear location** removes it. The search box above the form's map finds Places by name or address, nearest the office first; a pick sets the location, fills an empty Name with a business's name, and pans the map to it. Places without a location stay on the list and the ballot. Members still type the Walk time. The office pin starts at 19 Charlotte St, Toronto; the admin moves it with `set-office` (see Accounts).

The Worker keeps the Google Maps settings and gives them only to signed-in members through `GET /v1/map-config`; the app has no key at build time. Without a key and a map ID, without a server connection, or when Google's script cannot load, each screen says "Map not available." and works without it, and the Place form has no search box. A failed search says "Search not available.". Google gets map views, the office and Place locations, and the text typed in the search box; it gets no member data.

Google Cloud setup, once per Cloudflare deployment:

1. In a Google Cloud project with a billing account, enable the **Maps JavaScript API** and **Places API (New)**.
2. Create a map ID (Google Maps Platform > Map management, type JavaScript). Advanced Markers need it. Put it in the repository variable `GOOGLE_MAPS_MAP_ID`; the `Deploy` workflow passes it to the Worker.
3. Create an API key and restrict it to the Maps JavaScript API and Places API (New) (API restrictions).
4. Set a daily quota cap on the Maps JavaScript API and on Places API (New) (Quotas), so a leaked key cannot cost money. The key is visible to the app by design; the restriction and the cap limit misuse.
5. Store the key with `npx wrangler secret put GOOGLE_MAPS_API_KEY` in `crates/server`. Rotate it the same way; the app needs no new build.

HTTP referrer (website) restriction: Google documents only `http` and `https` referrers and says other schemes are partly supported. The Tauri webview loads the app from `tauri://localhost` (macOS, Linux) or `http://tauri.localhost` (Windows). This was not checked with a real key yet, so leave the key without a referrer restriction until step 7 of `docs/qa/manual-checklist.md` shows the map loads with one on every OS.

For local development, add `GOOGLE_MAPS_API_KEY=` and `GOOGLE_MAPS_MAP_ID=` lines to `crates/server/.dev.vars`.

## Deploy

The `Deploy` workflow (`.github/workflows/deploy.yml`) deploys the Worker after CI passes on a push to main, and when run from the Actions tab. It applies the D1 migrations to the remote database, then deploys. A migration therefore reaches production with no review step after CI.

Setup, once per Cloudflare account:

1. `npx wrangler login`, then in `crates/server` run `npx wrangler d1 create luncher`. Put the printed id in `database_id` in `crates/server/wrangler.toml` and commit it; the id is not secret. Leave `preview_database_id` as it is: local development and `--local` use that database.
2. Create a Cloudflare API token (My Profile > API Tokens) from the **Edit Cloudflare Workers** template, and add the permission **Account > D1 > Edit**.
3. In GitHub (Settings > Secrets and variables > Actions), add the secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`, and the variable `GOOGLE_MAPS_MAP_ID` (see Map).
4. Run the workflow once from the Actions tab. The first deploy prints the Worker URL, `https://luncher-server.<subdomain>.workers.dev`.
5. In `crates/server`, set the Worker secrets once: `npx wrangler secret put SESSION_SECRET` (the output of `openssl rand -hex 32`) and `npx wrangler secret put GOOGLE_MAPS_API_KEY`. A deploy keeps them.
6. Set the repository variable `LUNCHER_SERVER_URL` to the Worker URL. Each deploy then checks its `/health`, and the installers talk to it; with no variable, they talk to `https://luncher-server.franscaraveli.workers.dev`.
7. Create the first member: `cargo run -p luncher-admin -- create ... --remote` (see Accounts).

## Installers and releases

The `Release` workflow (`.github/workflows/release.yml`) builds the installers: a universal `.dmg` for macOS, an `.exe` and `.msi` for Windows, and a `.deb` and `.AppImage` for Linux. Run it from the Actions tab to get the installers as workflow artifacts, or push a `v*` tag to also create a draft GitHub release.

- The installed app talks to the repository variable `LUNCHER_SERVER_URL`, else the deployed Worker `https://luncher-server.franscaraveli.workers.dev`. The build log prints the URL.
- macOS builds are signed and notarized when the secrets `APPLE_CERTIFICATE` (base64 `.p12`), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (app-specific) and `APPLE_TEAM_ID` exist.
- Local macOS builds: an ad-hoc signed app gets a new code signature on each build, so the keychain asks again for the saved session ("Always Allow" keeps only for that build). Run `just signing-identity` once; it adds a self-signed "Luncher Local" code-signing identity to the login keychain. Then `just bundle <url> "Luncher Local"` (or `APPLE_SIGNING_IDENTITY="Luncher Local" just bundle`) signs every build the same way, and one "Always Allow" lasts. The first signing can ask to let `codesign` use the key. The identity is for this Mac only: other Macs still see an unsigned app.
- Windows builds are signed when `WINDOWS_CERTIFICATE` (base64 `.pfx`) and `WINDOWS_CERTIFICATE_PASSWORD` exist.
- The release notes say which builds are unsigned. Unsigned builds show an OS warning on first launch; the [manual checklist](./docs/qa/manual-checklist.md) says how to open them.

Before you publish a release, run the manual checklist on each OS.

## Before real data goes in

ADR 0003 stores team members' dietary Restrictions with an outside vendor (Cloudflare). Get sign-off from the data-policy owner first.
