# 04: Nominations

Status: ready-for-agent
Blocked by: 03

**What to build:** A Team member nominates a Place. The Nomination is not tied to a day and stays open until its Place wins a Lunch or the nominator withdraws it. Members see all open Nominations and who made each. Only the nominator can withdraw a Nomination.

**Seams:** `server` application layer; `api` contract fixtures.

- [ ] A member can nominate a Place; the nominator is always the signed-in member.
- [ ] The list of open Nominations shows the Place and the nominator.
- [ ] The nominator can withdraw their Nomination; another member's withdraw request is refused.
- [ ] No route sets a Nomination to won.
- [ ] The app has a Nominations screen.
- [ ] Fixtures for the new requests and responses round-trip.

## Parent

[Luncher v1 spec](../spec.md)
