# Luncher v1

Category: enhancement

## Problem Statement

Every day the team loses time to choose where to eat lunch. Nobody knows who is coming, and suggestions ignore what Attendees can eat. Places that serve the wrong food get votes. People who must be back early find out too late that a Place is too far. Nobody remembers which Places the team visited recently, so the same few win again and good suggestions get lost.

## Solution

Luncher is a desktop tray app (ADR 0001). It starts at login and sends native OS notifications. Any Team member can start today's Lunch. The Lunch has a Format (eat out or order in) and a Departure time. Team members join as Attendees and bring their Restrictions. Luncher builds the ballot from open Nominations. It keeps only Places that serve every Attendee's Restrictions and match the Format. If no Nomination is eligible, it uses Recent winners. A Place that cannot get an Attendee back by their Time limit gets a flag, but it stays votable. Attendees approve every Candidate they are happy with. Voting closes automatically shortly before the Departure time. The Candidate with the most approvals wins, and a tie goes to the Place the team visited least recently. Everyone gets a "Result" notification. A winning Place closes its Nominations.

Shared data lives in a Rust monolith on Cloudflare (ADR 0003). An admin creates the accounts by hand (ADR 0002).

## User Stories

### Accounts and sign-in

1. As an admin, I want to create a Team member account by hand, so that only the team can use Luncher.
2. As an admin, I want self sign-up to be disabled, so that no outsider can create an account and read dietary data.
3. As an admin, I want to remove the account of a Team member who leaves, so that they can no longer see team data.
4. As an admin, I want to reset a Team member's password, so that a locked-out Team member can sign in again.
5. As a Team member, I want to sign in once on each laptop, so that the tray app keeps my session.
6. As a Team member, I want to sign out, so that I can give my laptop to a different person.
7. As a Team member who is not signed in, I want the app to show only the sign-in screen, so that no team data shows without sign-in.

### Tray app and notifications

8. As a Team member, I want Luncher to start at login and stay in the tray, so that I do not miss notifications when I close the window.
9. As a Team member, I want a native OS notification when someone starts today's Lunch, so that I can join and vote in time.
10. As a Team member, I want a native OS notification with the result when voting closes, so that I know where we eat.
11. As a Team member, I want to open the Luncher window from the tray icon, so that I can see today's Lunch fast.
12. As a Team member, I want the app to reconnect after sleep or a network failure, so that my laptop gets later events.
13. As a Team member on macOS, Windows or Linux, I want an installer for my OS, so that I can install Luncher without a security warning (when signing is in place).
14. As a Team member with an older app version, I want the app to keep working after a server deploy, so that I do not have to update on the same day.

### Restrictions

15. As a Team member, I want to choose my Restrictions from the shared list, so that the ballot shows only Places I can eat at.
16. As a Team member, I want to add a new Restriction to the shared list, so that the team can record a dietary rule that is not on the list yet.
17. As a Team member, I want to edit only my own Restrictions, so that nobody can change or delete my dietary data.
18. As a Team member, I want my Restrictions to count only for the Lunches I attend, so that my rules do not filter the ballot of a Lunch I skip.

### Places

19. As a Team member, I want to add a Place with its name, Walk time and Services (dine-in, takeaway, delivery), so that it can become a Candidate.
20. As a Team member, I want to mark the Restrictions a Place serves, so that the ballot can filter it correctly.
21. As a Team member, I want an unmarked Restriction to count as not served, so that the app never suggests a Place that could make an Attendee ill.
22. As a Team member, I want a new Restriction to count as not served by every existing Place until someone marks it, so that the filter stays safe.
23. As a Team member, I want to edit the details of a Place, so that the information stays correct.

### Nominations

24. As a Team member, I want to nominate a Place, so that it is on the ballot of each later Lunch where it is eligible.
25. As a Team member, I want my Nomination to stay open across Lunches, so that I do not have to nominate the Place again every day.
26. As a Team member, I want to withdraw my Nomination, so that a Place I no longer suggest leaves the ballot.
27. As a Team member, I want a Nomination to close when its Place wins a Lunch, so that winners do not stay on the ballot.
28. As a Team member, I want to see all open Nominations and who made them, so that I know what is on offer.

### Starting and joining a Lunch

29. As a Team member, I want to start today's Lunch with a Format and a Departure time, so that the team can begin to decide.
30. As a Team member, I want the app to stop me from starting a second Lunch on a day that already has one, so that the team does not split its votes.
31. As a Team member, I want to join today's Lunch as an Attendee, so that my Restrictions and Vote count.
32. As a Team member, I want my first Vote to make me an Attendee, so that I do not have to join in a separate step.
33. As an Attendee, I want to set my Time limit for this Lunch, so that the ballot flags Places that cannot get me back in time.
34. As an Attendee, I want to see the list of the other Attendees, so that I know who is coming.
35. As a Team member, I want no Lunch to exist on a day when nobody starts one, so that the app does not create empty Lunches.

### Ballot

36. As an Attendee, I want the ballot to show only Candidates that serve every Attendee's Restrictions, so that every Attendee can eat at the winner.
37. As an Attendee, I want the ballot to show only Places with a Service that matches the Format, so that an eat-out Lunch shows dine-in Places and an order-in Lunch shows delivery or takeaway Places.
38. As an Attendee, I want the ballot to change when a new Attendee joins with Restrictions, so that the ballot is always correct for the people who come.
39. As an Attendee, I want the ballot to use Recent winners when no open Nomination is eligible, so that the ballot is never empty when the team has eligible history.
40. As an Attendee, I want a clear message when there are no Candidates, so that the team knows it must nominate an eligible Place.
41. As an Attendee, I want a flag on Candidates that cannot get an Attendee back by their Time limit, so that I can avoid them.
42. As an Attendee, I want flagged Candidates to rank lower but stay votable, so that a soft limit does not block the team.
43. As an Attendee, I want to filter the ballot by maximum Walk time, so that I can find near Places fast.
44. As an Attendee, I want to see the Walk time and Services of each Candidate, so that I can decide with good information.

### Voting

45. As an Attendee, I want to approve every Candidate I am happy with, so that my Vote shows all my acceptable choices.
46. As an Attendee, I want to change my Vote until voting closes, so that I can react to new Candidates.
47. As an Attendee, I want the Format to lock when the first Vote is cast, so that the ballot does not change under the voters.
48. As a Team member, I want to change the Format before the first Vote, so that the team can correct a mistake.
49. As an Attendee, I want approvals for a Place that stops being a Candidate to stop counting, so that the result never picks an ineligible Place.
50. As an Attendee, I want to see the live approval count of each Candidate, so that I can see which way the vote goes.
51. As an Attendee, I want voting to close automatically shortly before the Departure time, so that nobody has to close it by hand.
52. As an Attendee, I want the Candidate with the most approvals to win, so that the result reflects the team.
53. As an Attendee, I want a tie to go to the tied Place the team visited least recently, so that the team gets variety.
54. As an Attendee, I want a clear result when nobody voted, so that the team knows that no Place won.

## Implementation Decisions

- **Platform.** A Tauri desktop app for macOS, Windows and Linux. It lives in the tray and starts at login (ADR 0001).
- **Backend.** One Rust monolith on Cloudflare Workers (`workers-rs`), with Durable Objects and D1 (ADR 0003). Accounts are admin-created, with no self sign-up (ADR 0002).
- **Cargo workspace.** One workspace with five crates:
  - **`core`**: Lunch domain core. Pure functions. No I/O, no async, no clock reads. Builds for native and `wasm32`.
  - **`api`**: wire types (requests, responses, realtime events) with serde. The app and the server both depend on it.
  - **`server`**: the Worker monolith. HTTP routes, auth, the Lunch Durable Object, D1 storage.
  - **`app`**: the Tauri tray app (Rust side) and its frontend.
  - **`admin`**: a CLI for the admin: create account, remove account, reset password.
- **Frontend.** The `app` frontend comes from `create-tauri-ui` (upstream `github.com/agmmnn/tauri-ui`, run with `bunx create-tauri-ui@latest`), with the Vite + React adapter, TypeScript, Tailwind and shadcn/ui. Add components with the shadcn CLI. The frontend has no domain rules: it calls the Rust side of `app` through Tauri `invoke` and gets ballots, counts and errors from there. The Rust side owns the `ApiClient`, the WebSocket, the keychain session and OS notifications.
- **Map.** The app embeds a Google map (Maps JavaScript API through `@vis.gl/react-google-maps`). The Worker keeps the key and map ID and gives them to signed-in Team members through `GET /v1/map-config`. A Place has an optional location; the office location lives in `settings`; migration 0009 sets it once to 19 Charlotte St when none is set, and after that only the `admin` CLI (`set-office`, `clear-office`) changes it. The Place form searches Google Places by name or address near the office. Details in tickets 11 and 12.
- **Code style.** Domain logic is pure functions over immutable values: commands go in, new values or errors come out. Use `Result`/`Option`, iterators and enums. Do not use strict FP tools (no effect systems, monad stacks or free monads). Side effects stay at the edges, in `server` and `app`.
- **Dependency injection.** Each port is a trait: `Clock`, `LunchStore`, `PlaceStore`, `AccountStore`, `Notifier` (realtime fan-out), `PasswordHasher`, `IdGen`. The application layer of `server` gets them through generics or constructor arguments, never through globals. Production wiring uses Cloudflare bindings (D1, Durable Object, `Date`). Tests use in-memory fakes. The `app` crate injects its `ApiClient` and `OsNotifier` the same way.
- **`core` interface.**
  - `build_ballot(lunch, attendees, places, open_nominations, recent_winners, now) -> Ballot`. The Ballot lists the Candidates, the source of each (Nomination or Recent winner), the Time limit flags, and the rank order (unflagged first, then flagged).
  - `apply_command(state, command, now) -> Result<State, DomainError>`. Commands: StartLunch, SetFormat, Join, SetTimeLimit, CastVote, CloseVoting.
  - `filter_by_walk_time(ballot, max_walk_minutes) -> Ballot`. A view filter for one Attendee. It does not change the Lunch.
  - `approval_counts(state, ballot) -> counts per Candidate`. Used for the live count and by `tally`.
  - `tally(state, ballot, visits) -> LunchResult`. Either a winner Place or "no winner".
  - `nominations_to_close(result, open_nominations) -> Vec<NominationId>`.
  - `voting_closes_at(departure_time, settings) -> time`.
- **Server: command handling.** Clients send each Lunch command to the server. The server routes it to that day's Lunch Durable Object. The Durable Object loads the state, runs `core::apply_command`, saves it to D1 and sends the change to all connected apps. Clients never write Lunch, Attendance or Vote data directly, so the server enforces the Format lock, the closed state and the one-Lunch-per-day rule. One Durable Object for each Lunch processes commands one at a time, so concurrent Votes do not overwrite each other.
- **Server: voting close.** At StartLunch, the Lunch Durable Object sets an alarm at `voting_closes_at`. The alarm runs `tally`, writes the Result, closes the winning Nominations, records the Visit and sends the "Result" event. It is the one writer of the Result, so voting closes even when no tray app is running.
- **Server: authorization.** Every route except sign-in needs a valid session token.
  - Any member can create Restrictions and create or edit Places.
  - A member can change only their own Restrictions list.
  - A member can create a Nomination only with themselves as nominator. Only the nominator can withdraw it.
  - Only the Lunch Durable Object writes Lunch, Attendance, Vote and Visit data, or sets a Nomination to won.
  - No route creates an account. Only the `admin` CLI does, with an admin credential.
- **Auth.** The server stores password hashes in D1 (argon2, with parameters that fit the Worker CPU limit) and issues signed session tokens. The tray app keeps the token in the OS keychain, so each member signs in once on each laptop.
- **Realtime.** The app opens a WebSocket to the server and gets `LunchStarted`, `LunchChanged` and `Result` events (types in `api`). The app turns `LunchStarted` and `Result` into OS notifications. After sleep or a network failure, it reconnects and reloads today's Lunch.
- **Data model (D1 tables).** team_member (id, name, password_hash), restriction (id, name), member_restriction (member_id, restriction_id), place (id, name, walk_minutes, services, served_restriction_ids), nomination (id, place_id, nominator_id, status open|won|withdrawn), lunch (id, date UNIQUE, format, departure_time, started_by, format_locked, status open|closed, winner_place_id NULL), attendance (lunch_id, member_id, time_limit NULL), vote (lunch_id, member_id, approved_place_ids), visit (place_id, date), settings (singleton). Migrations use Wrangler D1 migrations.
- **Contract.** The app and the server deploy separately, and installed apps can be older than the server. The `api` crate is the one authoritative wire contract, and the server team owns it. A change to `api` can only add optional fields or new event types. A breaking change needs a new route version, and the server serves the old version until all apps update. `core` types never go on the wire directly.
- **Eligibility.** A Place is a Candidate when it serves every Restriction of every current Attendee and offers a Service that matches the Format (eat out → dine-in; order in → delivery or takeaway). The ballot uses eligible open Nominations. When none is eligible, it uses Recent winners: filter all Visits to eligible Places, then take the N most recent distinct Places.
- **Time limit flag.** For an eat-out Lunch, flag a Candidate for an Attendee when `departure_time + 2 × walk_minutes + eat_minutes > time_limit`. For an order-in Lunch, a Place that offers delivery gets a flag when `departure_time + eat_minutes > time_limit`. A Place that offers takeaway but no delivery gets a flag when `departure_time + 2 × walk_minutes + eat_minutes > time_limit`.
- **Settings (team-wide, with defaults).** Recent winners count N = 5. Voting close lead = 10 minutes before the Departure time. eat_minutes = 30.
- **Votes and eligibility changes.** When a Place stops being a Candidate for any reason (a new Attendee, a withdrawn Nomination, a Place edit, a Format change), approvals for that Place stay stored but do not count in the live count or the tally.
- **Format lock.** `format_locked` becomes true at the first CastVote. After that, SetFormat fails.
- **Visits.** A Visit is recorded only when a Place wins a Lunch. "Visited least recently" uses these Visits.
- **Tie-break.** Among tied Places, the winner is the Place with the oldest last Visit. A Place with no Visit counts as the oldest. If there is still a tie, the Place with the lowest name in alphabetical order wins.
- **No winner.** No votes, or zero approvals for every Candidate, gives "no winner". No Nomination closes and no Visit is recorded.
- **Build and release.** CI runs `cargo test --workspace`, builds `server` for `wasm32` and deploys it with Wrangler, and builds installers for macOS, Windows and Linux. The macOS build is signed and notarized, and the Windows build is signed, when the signing credentials exist. Without them, the build is unsigned and the release notes say so.

## Testing Decisions

- A good test drives behaviour through the seam and checks visible outcomes: ballot contents, flags, rank, Result, errors, HTTP status codes and events. Tests do not check internal helpers or table layout.
- **Seam 1: `core`.** Native `cargo test` with fixture builders for Team members, Places, Restrictions, Nominations and Lunches. Cover: Restriction filtering, including an unmarked and a newly added Restriction; Format/Service match for each Format; the Recent-winners fallback and the empty ballot; Time limit flags and rank for both Formats, including takeaway-only and delivery Places; the Walk time filter; live approval counts; Format lock; approval tally; each tie-break level; no winner; approvals that stop counting after a Place becomes ineligible for each reason; Nomination closure; `voting_closes_at`; refused commands (second StartLunch, SetFormat after lock, CastVote after close).
- **Seam 2: `server` application layer.** Native `cargo test` that calls the server's request handler with injected in-memory fakes (`LunchStore`, `PlaceStore`, `AccountStore`, a fixed `Clock`, a recording `Notifier`). Cover: every route refuses a missing or bad token; a member cannot change another member's Restrictions or withdraw another member's Nomination; no route writes Lunch, Attendance, Vote or Visit data except through commands; SetFormat after the first Vote and CastVote after close are refused; the second StartLunch on the same date is refused; the close alarm writes the Result, closes Nominations, records the Visit and sends `Result`; no route creates an account.
- **Contract fixtures.** The `api` crate has JSON fixture files for each request, response and event, including error bodies and null optional fields. Tests in `api` check that each fixture deserializes and serializes back the same. The server tests and the app's `ApiClient` tests both load these fixtures. A fixture from an earlier release must still deserialize.
- **Cloudflare smoke test.** One test runs the built Worker in `wrangler dev` with a local D1. It signs in, starts a Lunch, casts a Vote, fires the alarm and checks the `Result` event. It proves the production wiring, not the rules.
- **Frontend.** Vitest tests render each screen against a fake Tauri backend (`crates/app/ui/src/test/fake-tauri.ts`). The frontend holds no domain rules, so the `core` and `server` seams cover the rules.
- **Manual QA.** Tray, autostart, OS notifications, reconnect, keychain session, UI and installer signing get a manual QA checklist on each OS before release.
- **Prior art.** None. The repo has no code or tests yet. The first tests set the pattern.

## Out of Scope

- Web, PWA, mobile and Slack clients (ADR 0001).
- Self sign-up and an in-app admin console. The admin uses the `admin` CLI (ADR 0002, ADR 0003).
- Notifications while the app is not running (ADR 0001).
- Placing delivery orders, payment and splitting the bill.
- Route calculation and automatic Walk time. Team members type in the Walk time; the map only shows locations.
- More than one Lunch on the same day, and Lunches for a future day.
- Leaving a Lunch after joining.
- Ratings or reviews of Places.
- Real dietary data before the data-policy owner signs off (ADR 0002).

## Further Notes

- **Blocker before real data.** ADR 0003 (like ADR 0002) puts dietary Restrictions, which are personal health information, with an outside vendor. Company policy forbids employee PII on external services without approval. Use only test data until the data-policy owner signs off.
- **Signing.** macOS needs an Apple Developer account for signing and notarization. Unsigned Windows builds trigger SmartScreen (ADR 0001).
- **Values the user confirmed.** The glossary does not settle these. The user accepted them: Recent winners N = 5, voting close lead = 10 minutes, eatMinutes = 30 (all team Settings); a Visit means a Lunch win; final tie-break by alphabetical name; "no winner" when every Candidate has zero approvals.

## Comments

- 2026-12-05: Backend changed from a third-party BaaS to a Rust monolith on Cloudflare in a Cargo workspace, with light FP and trait-based dependency injection (ADR 0003). Seam 2 changed from BaaS emulator rules to the server application layer with injected fakes. Added the `api` wire contract and fixtures.
- 2026-12-07: Added the Place map (ticket 11). Maps moved out of Out of Scope; route calculation and automatic Walk time stay out of scope.
- 2026-12-07: Ticket 11 changed from MapLibre + OpenFreeMap to the Google Maps JavaScript API. Google Cloud is a new outside vendor; it gets no Team member data. The `admin` CLI gets office-location commands.
- 2026-12-07: Added Place search (ticket 12): the Place form searches Google Places (Places API (New)) by name or address, biased to the office. Google now also gets the typed search text; it still gets no Team member data. Migration 0009 sets the default office to 19 Charlotte St, Toronto (43.6465784, -79.3938846) when none is set.
