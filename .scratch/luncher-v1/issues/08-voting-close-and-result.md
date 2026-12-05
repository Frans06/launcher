# 08: Voting close and Result

Status: ready-for-agent
Blocked by: 07

**What to build:** Voting closes automatically at `voting_closes_at` (default 10 minutes before the Departure time) by a Durable Object alarm, also when no app is running. The Candidate with the most approvals wins. A tie goes to the Place with the oldest last Visit (no Visit counts as oldest), then to the first name in alphabetical order. No votes or zero approvals gives "no winner". A win closes the Place's Nominations and records a Visit. All connected apps show a "Result" OS notification.

**Seams:** `core`; `server` application layer; `api` contract fixtures; Cloudflare smoke test.

- [ ] `voting_closes_at` uses the Settings lead time.
- [ ] `tally` picks the most approvals and applies each tie-break level.
- [ ] No votes, or zero approvals for every Candidate, gives "no winner"; no Nomination closes and no Visit is recorded.
- [ ] The alarm writes the Result, sets the winner's Nominations to won and records the Visit.
- [ ] After close, CastVote is refused.
- [ ] A `Result` event goes to connected apps, and the app shows an OS notification.
- [ ] Fixtures for `Result` round-trip.
- [ ] The smoke test casts a Vote, fires the alarm and checks the `Result` event.

## Parent

[Luncher v1 spec](../spec.md)
