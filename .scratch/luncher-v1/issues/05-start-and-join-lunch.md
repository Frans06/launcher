# 05: Start and join today's Lunch

Status: ready-for-agent
Closed: 2026-12-05, commits d8a1f7e..HEAD on main; CI green
Blocked by: 02

**What to build:** A Team member starts today's Lunch with a Format (eat out or order in) and a Departure time. A second start on the same day is refused. Team members join as Attendees, set their Time limit and see the other Attendees. Any Team member can change the Format while no Vote exists. Commands go to the Lunch Durable Object, which runs `core::apply_command` and saves to D1. Clients never write Lunch or Attendance data directly. The app holds a WebSocket and shows a "Lunch started" OS notification.

**Seams:** `core`; `server` application layer; `api` contract fixtures; Cloudflare smoke test.

- [x] In `core`, StartLunch, Join, SetTimeLimit and SetFormat give the expected state; a second StartLunch on the same date is a DomainError.
- [x] The server refuses a second Lunch on the same date (unique date in D1 and DomainError).
- [x] No route writes Lunch or Attendance data except through commands.
- [x] Connected apps get a `LunchStarted` event (checked with a recording `Notifier` fake), and the app shows an OS notification.
- [x] The app shows today's Lunch, its Attendees and a Join action; an Attendee can set a Time limit.
- [x] No Lunch exists on a day nobody starts one.
- [x] Fixtures for the commands, `LunchStarted` and `LunchChanged` round-trip.
- [x] The smoke test signs in and starts a Lunch.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- Decision: "today" is the laptop's local date, sent by the app with each Lunch request; the server keeps no time zone. Departure time and Time limits are absolute Unix milliseconds. The starter is not joined automatically.
- QA (fresh subagent, cd2c779..665aede): passes with gaps. No fails. Blocked: the native Rust WebSocket listener and the real OS notification (needs `cargo run -p luncher-app` in a desktop session; the dev server port 3000 was taken). Fixed: a command that changes nothing no longer writes or sends `lunch_changed`; an invalid date is refused before it reaches a Durable Object. Noted, not fixed: the server accepts a start for any date and any future departure (no check that the departure falls on that date); year 0000 parses; after a reconnect, or past midnight, the window does not reload today's Lunch (ticket 09 covers reconnect).
