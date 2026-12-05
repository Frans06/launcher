# 07: Voting

Status: ready-for-agent
Blocked by: 06

**What to build:** An Attendee approves every Candidate they are happy with and can change the Vote until voting closes. A Team member's first Vote makes them an Attendee. The first Vote locks the Format. The app shows live approval counts. Approvals for a Place that stops being a Candidate stay stored but do not count. The Lunch Durable Object processes Votes one at a time.

**Seams:** `core`; `server` application layer; `api` contract fixtures.

- [ ] CastVote records the approvals and replaces the earlier Vote of that Attendee.
- [ ] A first Vote by a Team member who did not join makes them an Attendee.
- [ ] After the first Vote, SetFormat is refused.
- [ ] `approval_counts` ignores approvals for Places that stopped being Candidates for each reason: new Attendee, withdrawn Nomination, Place edit, Format change before lock.
- [ ] Two concurrent Votes both count.
- [ ] Connected apps see the live counts change.
- [ ] Fixtures for CastVote and the counts round-trip.

## Parent

[Luncher v1 spec](../spec.md)
