# 05: Start and join today's Lunch

Status: ready-for-agent
Blocked by: 02

**What to build:** A Team member starts today's Lunch with a Format (eat out or order in) and a Departure time. A second start on the same day is refused. Team members join as Attendees, set their Time limit and see the other Attendees. Any Team member can change the Format while no Vote exists. Commands go to the Lunch Durable Object, which runs `core::apply_command` and saves to D1. Clients never write Lunch or Attendance data directly. The app holds a WebSocket and shows a "Lunch started" OS notification.

**Seams:** `core`; `server` application layer; `api` contract fixtures; Cloudflare smoke test.

- [ ] In `core`, StartLunch, Join, SetTimeLimit and SetFormat give the expected state; a second StartLunch on the same date is a DomainError.
- [ ] The server refuses a second Lunch on the same date (unique date in D1 and DomainError).
- [ ] No route writes Lunch or Attendance data except through commands.
- [ ] Connected apps get a `LunchStarted` event (checked with a recording `Notifier` fake), and the app shows an OS notification.
- [ ] The app shows today's Lunch, its Attendees and a Join action; an Attendee can set a Time limit.
- [ ] No Lunch exists on a day nobody starts one.
- [ ] Fixtures for the commands, `LunchStarted` and `LunchChanged` round-trip.
- [ ] The smoke test signs in and starts a Lunch.

## Parent

[Luncher v1 spec](../spec.md)
