# 02: Accounts and sign-in

Status: ready-for-agent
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
