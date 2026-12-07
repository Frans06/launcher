# 10: Sign-in rate limit

Status: ready-for-agent
Closed: 2026-12-07
Category: enhancement
Blocked by: 02

**What to build:** Limit how often `POST /v1/sign-in` runs, so nobody can make the Worker do unlimited argon2 work. Each sign-in attempt, with a known or an unknown email, costs one argon2id verify (m = 19 MiB, t = 2; about 12 ms natively), and that CPU time is billed on the Workers Paid plan. Choose between a Workers Rate Limiting binding in `wrangler.toml` (keyed by client IP and email) and a Cloudflare dashboard rule. A limited request answers 429 with an `ErrorBody` that the app shows on the sign-in screen.

- [x] Sign-in attempts above the limit answer 429 without an argon2 verify.
- [x] The app shows a "try again later" message for a 429.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- 2026-12-05: Split from ticket 02 by the user's decision on code review finding AD2. Ticket 02 caps the sign-in body at 4 KiB; rate limiting waits for this ticket.
- 2026-12-07: The user chose a Workers Rate Limiting binding in `wrangler.toml`, checked in code before the argon2 verify. Limits: 5 attempts per 60 s per client IP and email, and 20 attempts per 60 s per client IP. Work goes straight to main, as for tickets 03–09.
- 2026-12-07: Done in e203ca6 (server) and 05039b1 (app); CI green. QA passed both criteria on `wrangler dev`. Not verified: the limits on real Cloudflare (counts per location), and the sign-in screen text in the tray app (checked only at the Rust `ApiClient` seam). A request without `cf-connecting-ip` counts as client "unknown"; Cloudflare always sets the header in production.
