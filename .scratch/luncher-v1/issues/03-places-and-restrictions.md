# 03: Places and Restrictions

Status: ready-for-agent
Blocked by: 02

**What to build:** A Team member adds a Place with a name, Walk time and Services (dine-in, takeaway, delivery), marks the Restrictions it serves, and edits it. A Team member adds a Restriction to the shared list and chooses their own Restrictions. An unmarked Restriction, including a newly added one, counts as not served by a Place. A member can change only their own Restrictions.

**Seams:** `core`; `server` application layer; `api` contract fixtures.

- [ ] A member can add and edit a Place with Walk time, Services and served Restrictions.
- [ ] A Place must offer at least one Service.
- [ ] A member can add a Restriction to the shared list.
- [ ] A member can set their own Restrictions; a request to change another member's Restrictions is refused.
- [ ] In `core`, a Place does not serve a Restriction that is not marked on it, including a newly added Restriction.
- [ ] The app has Places and My Restrictions screens.
- [ ] Fixtures for the new requests and responses round-trip.

## Parent

[Luncher v1 spec](../spec.md)
