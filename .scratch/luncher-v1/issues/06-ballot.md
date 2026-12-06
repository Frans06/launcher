# 06: Ballot

Status: ready-for-agent
Closed: 2026-12-05, commits 3a8babb..HEAD on main; CI green
Blocked by: 04, 05

**What to build:** Each Attendee sees today's ballot. Candidates are Places that serve every Attendee's Restrictions and offer a Service that matches the Format. They come from open Nominations, or from Recent winners when no Nomination is eligible. Each Candidate shows Walk time and Services. A Candidate that cannot get an Attendee back by their Time limit has a flag and ranks lower but stays votable. An Attendee can filter the ballot by maximum Walk time. The ballot changes live when an Attendee joins. When there are no Candidates, the app says so.

**Seams:** `core`; `server` application layer; `api` contract fixtures.

- [x] `build_ballot` keeps only Places that serve every current Attendee's Restrictions.
- [x] Eat out accepts dine-in Places; order in accepts delivery or takeaway Places.
- [x] With no eligible open Nomination, the ballot is the N most recent distinct eligible winners (N from Settings, default 5).
- [x] An empty ballot gives a clear message.
- [x] Time limit flags follow the spec formulas for eat out, delivery and takeaway-only Places (eat_minutes default 30); flagged Candidates rank after unflagged ones.
- [x] `filter_by_walk_time` hides Candidates over the chosen Walk time and does not change the Lunch.
- [x] A new Attendee with Restrictions changes the ballot for all connected apps.
- [x] Fixtures for the ballot response round-trip.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- Decision: `build_ballot` takes Visits and Settings instead of the spec's `now`; no ballot rule reads the clock. Ties in rank go by Place name, ignoring case.
- QA (fresh subagent, 0fbd81e..260ca8c): passes with gaps. No fails. Not driven: the app's Rust side (stand-ins bridged `invoke`/`listen`). Fixed: an invalid Walk time filter showed a raw parse error (now a hint, and the full ballot); the ballot now also reloads every 30 s and on window focus, since Restriction and Nomination changes send no Lunch event. Noted, not fixed: the query parser accepts `+12` and `06`, and ignores `max_walk_minutes` with no `=`.
