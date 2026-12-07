# 11: Place map (Google Maps)

Status: ready-for-agent
Closed: 2026-12-07
Blocked by: 06

## Parent

[Luncher v1 spec](../spec.md)

## Problem Statement

Team members see Places only as a list with a typed Walk time. They cannot see where a Place is or how Places compare in distance. When they add a Place, they cannot record where it is. On the Lunch tab they cannot see where today's Candidates are, or which flagged Candidates are far away.

## Solution

The app shows an embedded Google map with a pin for the office and a pin for each Place that has a location. When a Team member adds or edits a Place, they click the map to set its location. The Lunch tab can show today's Candidates on the map, and flagged Candidates have a different pin colour. Clicking a pin shows the Place name, Walk time and Services. The map uses the Google Maps JavaScript API. The Worker keeps the API key and gives it only to signed-in Team members. Without a key or a network connection, every screen still works and shows "map not available" where the map would be. Members still type the Walk time; the map only shows locations.

## User Stories

1. As a Team member, I want to see a map of the office and the Places, so that I know where each Place is.
2. As a Team member, I want the office pin to look different from Place pins, so that I can find the start point fast.
3. As a Team member, I want to click a Place pin and see its name, Walk time and Services, so that I do not have to look it up in the list.
4. As a Team member adding a Place, I want to click the map to set its location, so that I do not have to type coordinates.
5. As a Team member editing a Place, I want to move or clear its location, so that I can correct a mistake.
6. As a Team member, I want Places without a location to stay in the list and on the ballot, so that old Places keep working.
7. As an Attendee, I want to see today's Candidates on the map, so that I can compare where they are before I vote.
8. As an Attendee, I want flagged Candidates to have a different pin colour, so that I can see which Places may not get someone back in time.
9. As an Attendee, I want the Walk time filter to also hide pins on the map, so that the map and the list show the same Candidates.
10. As a Team member whose app can reach the Luncher server but not Google, I want the screens to work without the map, so that I can still vote.
11. As an admin, I want to set the office location with the `admin` CLI, so that no member can move the office by mistake.
12. As an admin, I want the Google Maps key to live as a Worker secret, so that I can rotate it without a new app build.
13. As an admin, I want the key restricted and capped in Google Cloud, so that a leaked key cannot cost money.
14. As a Team member who is not signed in, I want no access to the map key, so that only the team can use it.
15. As a Team member with an older app version, I want the app to keep working after this server deploy, so that I do not have to update on the same day.

## Implementation Decisions

- **Map library.** The frontend uses the Google Maps JavaScript API through `@vis.gl/react-google-maps` (upstream `github.com/visgl/react-google-maps`, npm `@vis.gl/react-google-maps` 1.10.2 checked against upstream). Pins use Advanced Markers, which need a Google map ID.
- **Key and map ID delivery.** The Worker holds the key as the secret `GOOGLE_MAPS_API_KEY` and the map ID as the variable `GOOGLE_MAPS_MAP_ID`. The application layer gets them as an injected `MapConfig` constructor argument (both optional); `worker_entry` reads them from the env, and tests pass fixed values. A new route `GET /v1/map-config` returns, to a signed-in Team member, the key and map ID (or "not configured" when either is missing) and the optional office location. The app never has the key at build time. The Rust side of `app` gets the config through `ApiClient` and gives it to the frontend through Tauri `invoke`, like other server data.
- **Key restrictions (Google Cloud setup, documented in the README).** Restrict the key to the Maps JavaScript API. Set a daily quota cap on that API. Add an HTTP referrer restriction for the Tauri origins only when it works with them; check this during implementation and record the result in the README. The Maps JavaScript key is visible to the client by design; the restrictions and the cap limit its misuse.
- **Place location.** A Place has an optional `location` (latitude, longitude). A D1 migration adds two nullable columns to `place`. The server refuses a latitude outside -90..90 or a longitude outside -180..180. `PlaceInput` gets an optional `location` field. Create and edit keep their current whole-Place semantics: an edit request without `location` (or with null) stores no location, so the form always sends the current location back.
- **Office location.** The `settings` table gets an optional office location (D1 migration). Two new `admin` CLI commands change it: `set-office --lat <lat> --lng <lng>` and `clear-office`, with `--local` or `--remote` like the other commands. No HTTP route changes it. `GET /v1/map-config` returns it.
- **Contract.** The `api` crate stays the one wire contract. New fields are optional, and `map-config` is a new route, so older apps keep working.
- **Tauri CSP.** Add only the hosts that Google's current CSP guide for the Maps JavaScript API lists. Expected: `*.googleapis.com`, `*.gstatic.com`, `*.google.com`, `*.ggpht.com` and `*.googleusercontent.com` in the directives the guide names, `fonts.googleapis.com` in `style-src`, `fonts.gstatic.com` in `font-src`, and `blob:` in `worker-src`. Use the guide as the authority when it differs from this list. Add no host the guide does not list.
- **Failure behaviour.** When `map-config` says "not configured", the network is down, or the Google script fails to load, the map area shows "map not available" and the rest of the screen works.
- **Data sent to Google.** Only map views and the office and Place locations. No Team member data and no Restrictions.

## Testing Decisions

- A good test drives behaviour through the seam and checks visible outcomes: HTTP status and bodies, fixture round-trips, and what the screen shows. Tests do not check internal helpers or table layout.
- **`server` application layer** (native `cargo test` with injected fakes and a fixed `MapConfig`): Place create and edit with a location, and an edit without a location stores none; out-of-range coordinates are refused; a Place with no location is still a Candidate on the ballot; `map-config` refuses a missing or bad token, returns the key and map ID when both are set, returns "not configured" when either is missing, and returns the office location from the store; no route changes the office location.
- **`admin` CLI** (prior art `crates/admin/tests/commands.rs`): `set-office` writes the office location, refuses out-of-range values, and `clear-office` removes it.
- **`api` contract fixtures:** Place and `PlaceInput` with and without a location; `map-config` configured and not configured, each with and without an office location. A Place fixture from an earlier release (no location) still deserializes.
- **Frontend (Vitest with the fake Tauri backend, prior art `crates/app/ui/src/test/places.test.tsx` and `lunch.test.tsx`):** with "not configured" or a failed map load, the Places and Lunch screens show "map not available" and still work; the Place form sends, keeps and clears a location; the Walk time filter applies to the Candidate list given to the map; the map stand-in receives the office location and each Candidate with its flag. The Google map itself is replaced by a stand-in in these tests.
- **Manual QA (add to `docs/qa/manual-checklist.md`):** the real map loads in a release build on each OS; pins, pin colours and pin details are correct; clicking the map sets a location; the CSP shows no blocked requests in the webview console.

## Out of Scope

- Autofill of Place details from Google Places (name, address, Services, opening hours). It needs the Places API and its own ticket.
- Route calculation and automatic Walk time. Members still type the Walk time.
- Directions, Street View and opening hours.
- Any HTTP route that changes the office location.

## Further Notes

- **Cost.** At about 10 users and 6 Lunches a month, map loads stay inside Google's monthly free usage. Google still needs a billing account on the project. The quota cap stops surprise costs.
- **Google Maps terms.** Show the Google logo and attribution that the API adds; do not hide them with CSS.
- **Replaces** the MapLibre + OpenFreeMap plan from 2026-12-07.
- **New vendor.** Google Cloud (Maps JavaScript API, billing account) is a new outside vendor next to Cloudflare. It gets no Team member data.

## Comments

- 2026-12-07: The user chose the POC workflow for this ticket, as for tickets 03–10: commits go straight to main, TDD, full gate per commit, one QA pass, no 3-axis code review. Work starts after ticket 10 is committed, because both tickets change the same server files.
- 2026-12-07: QA found X1: with a key Google rejects, the whole window went blank. Fixed in aa87500 and 27ccc75: MapGuard wraps the tab screens and turns an error from Google's script into "Map not available." The third QA pass on 27ccc75 found no blank window in any run. The user accepted the remaining case, X1-R3, as it is: with a rejected key, about 1 s after a map opens, the screens on the open tab mount again and lose local state (an open Place form, "Show map", the Max walk filter). The open tab stays the same. Reason: it happens only with a wrong key or a used-up quota, the window is short, and the fixes that remove it (an own marker component, or lifting screen state) cost more than the loss.
- 2026-12-07: Done in 2fd7ea6 (contract, server, D1), 098e1cd (map-config), cbf8884 (admin set-office and clear-office), 1b002b2 (app command), 1220c03 (map in the app, CSP, README, manual checklist), aa87500 and 27ccc75 (X1); CI green. Not verified, because each needs a real Google key and map ID in a release build: real map rendering, pins and their colours, pin details, setting a location with a click on the map, X1 with a valid key, a webview console without CSP errors, and the referrer restriction. Manual checklist step 7 covers them.
