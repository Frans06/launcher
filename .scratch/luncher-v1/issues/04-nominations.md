# 04: Nominations

Status: ready-for-agent
Closed: 2026-12-05, commits 172a9b1..HEAD on main; CI green
Blocked by: 03

**What to build:** A Team member nominates a Place. The Nomination is not tied to a day and stays open until its Place wins a Lunch or the nominator withdraws it. Members see all open Nominations and who made each. Only the nominator can withdraw a Nomination.

**Seams:** `server` application layer; `api` contract fixtures.

- [x] A member can nominate a Place; the nominator is always the signed-in member.
- [x] The list of open Nominations shows the Place and the nominator.
- [x] The nominator can withdraw their Nomination; another member's withdraw request is refused.
- [x] No route sets a Nomination to won.
- [x] The app has a Nominations screen.
- [x] Fixtures for the new requests and responses round-trip.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- Decision: a member has at most one open Nomination of a Place (409 on a second); other members can nominate the same Place.
- QA (fresh subagent, d54d60a..d5f9871): passes with gaps. No fails. Not driven: the real Tauri app (a stand-in bridged `invoke`), and the "Add a Place first." empty state. Fixed: after a refused nominate or withdraw the screen now reloads its lists. Noted, not fixed: the server sorts names by lowercased byte order while the UI sorts with `localeCompare`, so non-ASCII names can reorder after a reload; a 403 on another member's withdrawn Nomination reveals that the id exists.
