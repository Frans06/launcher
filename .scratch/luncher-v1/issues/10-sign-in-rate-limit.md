# 10: Sign-in rate limit

Status: needs-triage
Blocked by: 02

**What to build:** Limit how often `POST /v1/sign-in` runs, so nobody can make the Worker do unlimited argon2 work. Each sign-in attempt, with a known or an unknown email, costs one argon2id verify (m = 19 MiB, t = 2; about 12 ms natively), and that CPU time is billed on the Workers Paid plan. Choose between a Workers Rate Limiting binding in `wrangler.toml` (keyed by client IP and email) and a Cloudflare dashboard rule. A limited request answers 429 with an `ErrorBody` that the app shows on the sign-in screen.

- [ ] Sign-in attempts above the limit answer 429 without an argon2 verify.
- [ ] The app shows a "try again later" message for a 429.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- 2026-12-05: Split from ticket 02 by the user's decision on code review finding AD2. Ticket 02 caps the sign-in body at 4 KiB; rate limiting waits for this ticket.
