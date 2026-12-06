# 02: Accounts and sign-in

Status: ready-for-agent
Closed: 2026-12-06
Blocked by: 01

**What to build:** An admin uses the `admin` CLI to create a Team member account, remove it and reset its password. No route creates an account. A Team member signs in from the app with email and password. The server checks the argon2 hash, with parameters inside the Worker CPU limit, and returns a signed session token. The app keeps the token in the OS keychain, so the member signs in once on each laptop, and can sign out. A member who is not signed in sees only the sign-in screen. Every route except sign-in refuses a missing or bad token. The `api` crate gets its first JSON fixtures.

**Seams:** `server` application layer; `api` contract fixtures.

- [ ] The `admin` CLI creates, removes and resets a Team member account.
- [ ] Sign-in with correct credentials returns a session token. Wrong credentials and a removed account are refused.
- [ ] Every protected route refuses a missing, bad or expired token (tested with an injected `AccountStore` fake and a fixed `Clock`).
- [ ] No HTTP route creates an account.
- [ ] The app keeps the session across restarts (keychain) and signs out on request.
- [ ] A member who is not signed in sees only the sign-in screen.
- [ ] JSON fixtures for the sign-in request, response and error body round-trip in `api` tests and load in `server` and app `ApiClient` tests.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- 2026-12-05: The user chose stacked PRs: this ticket starts on branch `feat/02-accounts-and-sign-in`, cut from `feat/01-walking-skeleton` (PR #1, open), and its PR targets that branch. `Blocked by: 01` is treated as satisfied for starting work. The ticket still closes only after its commits merge into `main`.
- 2026-12-05: Design decisions by the user, before implementation:
  - `/health` stays public. Sign-in and `/health` are the only routes that need no token; `/health` returns no team data. Reason: the tray app shows server reachability before sign-in.
  - Members sign in with email and password. A migration adds `team_member.email`, UNIQUE, stored trimmed and lowercased; sign-in matches it case-insensitively. Reason: the ticket says email; the spec's table had no email column.
  - The server runs on the Workers Paid plan. Passwords use argon2id with m=19 MiB, t=2, p=1. The admin CLI hashes natively; the Worker only verifies.
  - The admin CLI writes D1 through `wrangler d1 execute DB --local|--remote` with escaped SQL. The admin credential is the admin's Cloudflare login. No HTTP route creates an account.
  - Session tokens are HMAC-SHA256-signed with the Worker secret `SESSION_SECRET`, carry member id, issued-at and expires-at, and live 90 days. Each protected request loads the account: a removed account, or a token issued before the last password reset, is refused. Sign-out deletes the token from the keychain.
  - Routes are versioned: `POST /v1/sign-in`, `GET /v1/me` (protected; returns the signed-in member; the app uses it to check a restored token).
  - Confirmed test seams besides the ticket's: admin CLI commands with a fake SQL runner; app `ApiClient` response parsing with the `api` fixtures and app session logic with a fake keychain; the smoke test creates an account with the admin CLI, signs in through `wrangler dev` and calls `/v1/me`.
- 2026-12-05: Code review round 1 decisions by the user:
  - AD2 (anyone can make sign-in do argon2 work; the body has no size limit): sign-in refuses a body over 4 KiB with 400 now. Rate limiting on `/v1/sign-in` (a Workers Rate Limiting binding or a Cloudflare dashboard rule) goes to a follow-up ticket. Reason: it keeps this PR in scope; floods stay unlimited until the follow-up ships.
  - ST7 (no test shows `DUMMY_HASH` does a full verify): add a test at the server's password module (new confirmed seam, `crates/server/tests/password.rs`).
  - SP2/AD1 (clock skew between the admin laptop and the Worker): D1 stamps `password_changed_at` with its own clock in the SQL, so the admin laptop's clock is not used. This keeps the recorded rule "a token issued before the last password reset is refused".
- 2026-12-05: Review round 2 and 3 fixes are in 7bd5421, cba2b3d and 02408d5; round 2 R2-SP3/R2-AD3 (the Worker reads the whole body before the 4 KiB cap) was dropped by verification because that read already existed and the AD2 decision covers only the sign-in cap. PR #2 targets `feat/01-walking-skeleton`.
- 2026-12-05: GitGuardian flagged the fixture token in `crates/api/fixtures/sign_in_response.json` (incident 42766957) as a generic high-entropy secret. It is a made-up test value, not a credential. The user's decision: mark the incident as a false positive in the GitGuardian dashboard; the fixture stays.
- 2026-12-06: Closed. PR #2 merged into `feat/01-walking-skeleton` after #1 had merged; the same commits landed on `main` through PR #3 (324ca9d). Post-merge CI on `main` passed.
- 2026-12-06: The user chose a POC workflow for tickets 03–09: commits go straight to `main`, no PRs and no 3-axis code review; TDD at confirmed seams, the full gate per commit and one QA pass per ticket stay.
