# 07: Voting

Status: ready-for-agent
Closed: 2026-12-05, commits 795c48d..82dc88a on main; CI green
Blocked by: 06

**What to build:** An Attendee approves every Candidate they are happy with and can change the Vote until voting closes. A Team member's first Vote makes them an Attendee. The first Vote locks the Format. The app shows live approval counts. Approvals for a Place that stops being a Candidate stay stored but do not count. The Lunch Durable Object processes Votes one at a time.

**Seams:** `core`; `server` application layer; `api` contract fixtures.

- [x] CastVote records the approvals and replaces the earlier Vote of that Attendee.
- [x] A first Vote by a Team member who did not join makes them an Attendee.
- [x] After the first Vote, SetFormat is refused.
- [x] `approval_counts` ignores approvals for Places that stopped being Candidates for each reason: new Attendee, withdrawn Nomination, Place edit, Format change before lock.
- [x] Two concurrent Votes both count.
- [x] Connected apps see the live counts change.
- [x] Fixtures for CastVote and the counts round-trip.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- Decision: a member's stored Vote keeps approvals for Places the Walk time filter hides or that stopped being Candidates; the ballot returns it as `my_approved_place_ids`, and the app sends the whole list on each tick. Counts use the full ballot, before the Walk time filter. Votes are stored one row per voter (migration 0007, JSON list of Place ids).
- The smoke test sends eight concurrent Votes: with the Durable Object lock removed only 3 of 8 counted, so two voters did not prove the lock.
- QA (fresh subagent, 6ac529e..a1abc14): passes with gaps. No fails. Not driven: the Tauri UI (port 3000 held; no browser driver). Fixed in 82dc88a: a quick second tick could drop the first approval before the ballot reloaded; the "Voting makes you an Attendee" hint showed to Attendees too. Noted, not fixed: `approved_place_ids` has no size cap (a 6 MB body gets a generic 400); Nomination and Place changes alter counts without a Lunch event (app sees them on its 30 s or focus refresh).
