# 06: Ballot

Status: ready-for-agent
Blocked by: 04, 05

**What to build:** Each Attendee sees today's ballot. Candidates are Places that serve every Attendee's Restrictions and offer a Service that matches the Format. They come from open Nominations, or from Recent winners when no Nomination is eligible. Each Candidate shows Walk time and Services. A Candidate that cannot get an Attendee back by their Time limit has a flag and ranks lower but stays votable. An Attendee can filter the ballot by maximum Walk time. The ballot changes live when an Attendee joins. When there are no Candidates, the app says so.

**Seams:** `core`; `server` application layer; `api` contract fixtures.

- [ ] `build_ballot` keeps only Places that serve every current Attendee's Restrictions.
- [ ] Eat out accepts dine-in Places; order in accepts delivery or takeaway Places.
- [ ] With no eligible open Nomination, the ballot is the N most recent distinct eligible winners (N from Settings, default 5).
- [ ] An empty ballot gives a clear message.
- [ ] Time limit flags follow the spec formulas for eat out, delivery and takeaway-only Places (eat_minutes default 30); flagged Candidates rank after unflagged ones.
- [ ] `filter_by_walk_time` hides Candidates over the chosen Walk time and does not change the Lunch.
- [ ] A new Attendee with Restrictions changes the ballot for all connected apps.
- [ ] Fixtures for the ballot response round-trip.

## Parent

[Luncher v1 spec](../spec.md)
