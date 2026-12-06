# 03: Places and Restrictions

Status: ready-for-agent
Closed: 2026-12-05, commits 564b99c..HEAD on main; CI green
Blocked by: 02

**What to build:** A Team member adds a Place with a name, Walk time and Services (dine-in, takeaway, delivery), marks the Restrictions it serves, and edits it. A Team member adds a Restriction to the shared list and chooses their own Restrictions. An unmarked Restriction, including a newly added one, counts as not served by a Place. A member can change only their own Restrictions.

**Seams:** `core`; `server` application layer; `api` contract fixtures.

- [x] A member can add and edit a Place with Walk time, Services and served Restrictions.
- [x] A Place must offer at least one Service.
- [x] A member can add a Restriction to the shared list.
- [x] A member can set their own Restrictions; a request to change another member's Restrictions is refused.
- [x] In `core`, a Place does not serve a Restriction that is not marked on it, including a newly added Restriction.
- [x] The app has Places and My Restrictions screens.
- [x] Fixtures for the new requests and responses round-trip.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- QA (fresh subagent, 9845435..e7d5cdf): passes with gaps. No fails. Blocked: driving the native Tauri window (needs a desktop driver and a free dev port). Concerns noted, none fixed in this ticket: no length cap on Restriction and Place names; duplicate-name check ignores only ASCII case; the 403 message on a GET says "change"; a known path with another method answers 404, not 405; the app does not percent-decode ids on the server side. Fixed: a server refusal showed as "The server could not answer: ...".
