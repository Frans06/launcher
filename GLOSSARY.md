# Luncher

Helps a team decide where to eat for lunch on a given day, accounting for who is coming, what they can eat, and whether they go out or order in.

## Language

**Team member**:
A person with a Luncher account. Accounts are created by an admin; there is no self sign-up.
_Avoid_: User, colleague

**Lunch**:
One day's team meal and the decision about where it comes from. Any team member can start one; there is no Lunch on a day nobody starts one.
_Avoid_: Outing, event, session

**Attendee**:
A team member who has opted in to a specific Lunch, either explicitly or by voting. Only Attendees' Restrictions and Votes count for that Lunch.
_Avoid_: Participant, member, user

**Place**:
Somewhere the team can get lunch from.
_Avoid_: Restaurant, spot, venue, option

**Restriction**:
A dietary rule a team member has (e.g. vegetarian, gluten-free). It is hard: a Place that breaks an Attendee's Restriction cannot be a Candidate. Restrictions come from one shared list the team can extend. A Place serves only the Restrictions explicitly marked on it; anything unmarked, including a newly added Restriction, counts as not served.
_Avoid_: Dietary preference, requirement, time restriction

**Time limit**:
The clock time an Attendee must be back by for a particular Lunch. It is soft: Places that won't get them back in time are flagged and ranked lower, but stay votable.
_Avoid_: Time restriction, time constraint, minutes available

**Walk time**:
One-way walking minutes from the office to a Place. Used for Time limit flags and ballot filters.
_Avoid_: Distance

**Nomination**:
A team member's standing suggestion of a Place, not tied to any day. It stays open across Lunches until its Place wins a Lunch or the nominator withdraws it.
_Avoid_: Suggestion, proposal, pick

**Candidate**:
A Place on a Lunch's ballot that is eligible: it passes every Attendee's Restrictions and matches the Lunch's Format. Candidates come from open Nominations, or from Recent winners when no Nomination is eligible.
_Avoid_: Option, choice

**Recent winners**:
The last few eligible Places that won a Lunch; the fallback ballot when no open Nomination is eligible.
_Avoid_: Favourites, history

**Departure time**:
The time a Lunch sets off. Voting closes automatically shortly before it.
_Avoid_: Start time, deadline

**Vote**:
An Attendee's approval of the Candidates they'd be happy with. The Candidate with the most approvals wins; a tie goes to the tied Place the team visited least recently.
_Avoid_: Poll, ballot, ranking

**Service**:
A way a Place provides food: dine-in, takeaway, or delivery. A Place offers one or more.
_Avoid_: Ordering option, mode

**Format**:
Whether a Lunch is eat out or order in. Eat out accepts dine-in Places; order in accepts delivery or takeaway Places, since the team eats at the office either way. Fixed once the first Vote is cast.
_Avoid_: Lunch type, mode

## Relationships

- A **Lunch** has one **Format**, one **Departure time** and many **Attendees**
- Each **Attendee** may bring **Restrictions** to the **Lunch**
- A **Place** offers one or more **Services**
- A team member makes **Nominations**; each names one **Place**
- A nominated **Place** (or a **Recent winner**, when no Nomination qualifies) becomes a **Candidate** for a **Lunch** when it passes every **Attendee**'s **Restrictions** and offers a **Service** that matches the **Format**
- A **Nomination** closes when its **Place** wins a **Lunch**
- An **Attendee**'s **Time limit** flags **Candidates** but never removes them
- **Attendees** cast **Votes** on **Candidates**; the result picks the **Lunch**'s **Place**
