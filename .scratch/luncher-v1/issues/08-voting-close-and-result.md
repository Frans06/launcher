# 08: Voting close and Result

Status: ready-for-agent
Closed: 2026-12-05, commits 23f56cb..3bd1a1a on main; CI green
Blocked by: 07

**What to build:** Voting closes automatically at `voting_closes_at` (default 10 minutes before the Departure time) by a Durable Object alarm, also when no app is running. The Candidate with the most approvals wins. A tie goes to the Place with the oldest last Visit (no Visit counts as oldest), then to the first name in alphabetical order. No votes or zero approvals gives "no winner". A win closes the Place's Nominations and records a Visit. All connected apps show a "Result" OS notification.

**Seams:** `core`; `server` application layer; `api` contract fixtures; Cloudflare smoke test.

- [x] `voting_closes_at` uses the Settings lead time.
- [x] `tally` picks the most approvals and applies each tie-break level.
- [x] No votes, or zero approvals for every Candidate, gives "no winner"; no Nomination closes and no Visit is recorded.
- [x] The alarm writes the Result, sets the winner's Nominations to won and records the Visit.
- [x] After close, CastVote is refused.
- [x] A `Result` event goes to connected apps, and the app shows an OS notification.
- [x] Fixtures for `Result` round-trip.
- [x] The smoke test casts a Vote, fires the alarm and checks the `Result` event.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- Decisions: the tie-break on name ignores case, then falls back to the Place id so equal names always give the same winner. The Lunch carries `voting_closes_at_ms` and `winner` (a Place, `null` while open and for no winner); the `result` event carries the closed Lunch. The Lunch Durable Object re-arms its alarm after every request; a store failure fails the alarm so the runtime retries it. `record_result` writes the Lunch, the won Nominations and the Visit in one D1 batch. Order-in Results say "We order from …".
- QA (fresh subagent, 1c89c10..1a310ab): one fail. After close the ballot, rebuilt from open Nominations, left out the winner. Fixed in 3bd1a1a: GET ballot answers 409 once voting closed, and the Lunch tab shows only the Result. Follow-up QA on 3bd1a1a: passes with gaps. Not driven: the Tauri app and the OS notification (port 3000 held).
- Open product question: a Departure time less than the 10-minute lead ahead is accepted, and voting closes at once with no winner. Not refused yet; waiting for a decision.
- Noted, not fixed: a ballot refresh that races the alarm may briefly show "Voting for this Lunch closed." before the Result event hides the ballot.
