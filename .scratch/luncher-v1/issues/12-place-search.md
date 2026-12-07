# 12: Place search (Google Places autocomplete)

Status: ready-for-agent
Closed: 2026-12-07
Category: enhancement
Blocked by: 11

## Parent

[Luncher v1 spec](../spec.md)

## Problem Statement

When a Team member adds a Place, they type its name and then find it on the map by hand and click it to set the location. They cannot look up a Place near the office by name ("Banh Mi Boys") or by address ("392 Queen St W"). This is slow, and a location clicked by hand can be on the wrong building. A new deployment also has no office location until an admin runs `set-office`, so the map has no start point.

## Solution

The Place form gets a search box above its map. As the Team member types a name or an address, the box shows suggestions from Google, with Places near the office first. When they pick a suggestion, the form sets the location and the map moves to the new pin. When the Name is empty and the pick is a business, the form also fills in the Name. The Team member can still change the Name, the location and every other field before they save. They still type the Walk time.

A new D1 migration sets the office location to 19 Charlotte St, Toronto, ON M5V 2H5 when the deployment has no office at the time of the upgrade. After that, only `luncher-admin set-office` and `clear-office` change it.

When the map is not available (no key, no network, Google refused the key), the search box is not shown and the form works as it does now. When a search request fails, the box says "Search not available." and the rest of the form works.

## User Stories

1. As a Team member adding a Place, I want to type part of its name and pick it from a list, so that I do not have to find it on the map.
2. As a Team member adding a Place, I want to type an address and pick it from a list, so that I can add a Place that Google does not know by name.
3. As a Team member, I want Places near the office to come first in the list, so that I do not pick a Place with the same name in another city.
4. As a Team member, I want each suggestion to show the Place name and its address, so that I can tell two branches of the same chain apart.
5. As a Team member adding a Place, I want a picked business to fill in the empty Name, so that I do not have to type it.
6. As a Team member, I want a picked suggestion to set the location, so that the pin is on the right building.
7. As a Team member, I want the map to move to the picked location, so that I can check the pin.
8. As a Team member, I want to change the Name and the location after I pick a suggestion, so that I can fix what Google got wrong.
9. As a Team member editing a Place, I want to search too, so that I can set a location for an old Place that has none without changing its Name.
10. As a Team member, I want the form to save nothing until I click Save, so that a wrong pick costs nothing.
11. As a Team member, I want to clear the search box and close the list without changing the form, so that I can go back to typing by hand.
12. As a Team member whose app cannot reach Google, I want the form to work without the search box, so that I can still add a Place.
13. As a Team member, I want "Search not available." when a search fails, so that I know to set the location by hand.
14. As a Team member, I want the list to keep up as I type without a request on every key press, so that the search stays fast and inside Google's free usage.
15. As an admin of a deployment with no office, I want the office at 19 Charlotte St after the upgrade, so that the map has a start point without a manual step.
16. As an admin, I want `set-office` and `clear-office` to still work after the default is set, and a cleared office to stay cleared, so that I can move or remove the office.
17. As an admin of a deployment that already has an office, I want the migration to keep my office, so that an upgrade does not move it.

## Implementation Decisions

- **Google library.** Use the Places library of the Maps JavaScript API (Places API (New)): `AutocompleteSuggestion.fetchAutocompleteSuggestions` for suggestions and `PlacePrediction.toPlace()` with `fetchFields` for the picked Place's display name, formatted address and location. Do not use Google's `PlaceAutocompleteElement` widget: the box and list are the app's own components, so they match the rest of the form and the stand-in can replace the Google calls in tests. Use one `AutocompleteSessionToken` per search: create it on the first key press and drop it after a pick or when the box is cleared, so Google bills one session per pick.
- **Bias.** Every suggestion request sets `locationBias` to a circle around the office from `map-config`, with a radius of 2 km (walking range for lunch). Without an office, send no bias. Do not set `includedPrimaryTypes`, so names and addresses both match.
- **Typing.** Ask for suggestions after at least 3 characters and 300 ms without a key press. Show at most 5 suggestions. A response that arrives after a newer request was sent is dropped.
- **Module.** A new frontend module owns the Google search calls, with an interface the form uses: given text, a session and an optional office location, it returns suggestions (an id, a main text, a secondary text, and whether it is a business), and given a suggestion it returns `{ name, location }`. Like `GoogleMap`, the module is replaced by a stand-in in `test/setup.ts`.
- **One Google loader.** The search box and the form's map share one `APIProvider`, so the Maps script loads once with one key. Today `GoogleMap` creates its own `APIProvider`; move the provider out of `GoogleMap` into the Google-only code that `test/setup.ts` replaces, so Vitest never loads Google's script.
- **Where the box lives.** `PlaceMap` keeps the only copy of the config and failure checks. When it gets `onPick` (the Place form), it shows the search box above the map; the Places list and the Lunch tab do not pass `onPick` and get no box. So the box shows only when `map-config` has Google settings and the map has not failed in this session, and it sits inside `MapGuard` like the map.
- **Pick.** A pick sets the location to the Place's location. It sets the Name to the Place's display name only when the Name is empty and the suggestion is a business (Google's prediction types include `establishment`); a picked address never becomes the Name. Other fields do not change.
- **Camera.** The form's map centres on the picked location when it has one, else on the office. When a pick changes the location, the map pans to it. `GoogleMap` today sets only a default centre with the office first; it gains this behaviour. A click on the map still sets the location without moving the map.
- **Clear.** Clearing the box, or pressing Escape, closes the list and changes no form field.
- **Attribution.** The suggestion list shows Google's attribution ("Powered by Google" mark) under the suggestions, as Google's terms require for Places data shown outside a map.
- **Failure.** A failed suggestion or details request shows "Search not available." under the box. It does not mark the map failed, and the next search tries again.
- **Contract.** No change to `api`, the server routes or `PlaceInput`: the form already sends `name` and `location`. The Google place id and the address are not stored.
- **Default office.** Migration `0009` runs `UPDATE settings SET office_latitude = 43.6465784, office_longitude = -79.3938846 WHERE id = 1 AND office_latitude IS NULL`. The coordinates are those of 19 Charlotte St, Toronto, ON M5V 2H5 as Google Maps shows them. A migration runs once per deployment, so an office cleared with `clear-office` before the upgrade gets the default, and an office cleared after the upgrade stays cleared. This changes the parent spec's rule that only the `admin` CLI changes the office: the migration sets it once.
- **CSP.** The Places library calls `places.googleapis.com`, which `https://*.googleapis.com` in `connect-src` already allows. Change the CSP only if the manual check finds a blocked request.
- **Google Cloud.** The key must have Places API (New) enabled next to the Maps JavaScript API. Add it to the README Map section: the API to enable, the API restriction list on the key, and a daily quota cap for Places API (New) like the one for map loads.
- **Privacy.** Google gets the typed text, the office location and the session token. It gets no Team member data.

## Testing Decisions

- A good test drives behaviour through the seam and checks visible outcomes: what the form shows and what it sends to the server. Tests do not check debounce timers, token objects or internal helpers.
- **Frontend (Vitest with the fake Tauri backend and a search stand-in; prior art `crates/app/ui/src/test/places.test.tsx` and `crates/app/ui/src/test/map-stand-in.tsx`):**
  - Typing a name shows the stand-in's suggestions with name and address. The stand-in receives the office location from `map-config` as the bias, and no bias when there is no office.
  - On a new Place, picking a business fills the empty Name, shows the picked location on the form's map, and Save sends that name and location.
  - Picking an address sets the location and leaves the Name empty; picking anything when the Name has text keeps the Name.
  - After a pick, the Team member can edit the Name and click the map, and Save sends the edited values.
  - The edit form searches too: a pick sets the location and keeps the Place's Name.
  - Clearing the box closes the list and changes no field.
  - Typing several characters quickly sends one request to the stand-in, for the final text.
  - The stand-in shows the picked location as the map's centre.
  - A failed search shows "Search not available.", and the form still saves.
  - With "not configured" or a failed map, the search box is not shown and the form still saves.
  - A slow response that arrives after a newer one does not replace the newer suggestions.
- **D1 smoke test (prior art `crates/server/tests/smoke.test.mjs`):** the current assertion that a fresh database has `office: null` is replaced: after fresh migrations, `map-config` returns the default office; `clear-office` makes it null; `set-office` changes it.
- **Manual QA (add to step 7 of `docs/qa/manual-checklist.md`):** with a real key, typing "Banh Mi Boys" lists the branch near the office first; typing an address lists that address; a pick puts the pin on the right building; no CSP errors in the webview console.

## Out of Scope

- Filling Services, served Restrictions, opening hours or the Walk time from Google.
- Route calculation and automatic Walk time.
- Storing the Google place id or the address on a Place.
- Search on the Places list or the Lunch tab (only the Place form searches).
- A search box when the map is not available.
- Any HTTP route that changes the office location.

## Further Notes

- Ticket 11 kept this out of scope ("Autofill of Place details from Google Places ... needs the Places API and its own ticket"). This ticket covers the name and location only.
- **Cost.** About 10 Team members adding a few Places a month stay well inside Google's monthly free usage for Autocomplete and Place Details Essentials. The quota cap stops surprise costs.
- **Data sent to Google.** Ticket 11 sent Google only map views and the office and Place locations. This ticket adds the typed search text. Record that in the parent spec's Comments when this ticket is published.

## Comments

- 2026-12-07: The user chose the POC workflow for this ticket, as for tickets 03–11: commits go straight to main, TDD, full gate per commit, one QA pass, no 3-axis code review.
- 2026-12-07: QA on cca0263 found F15: when answers came out of order, a pick of a suggestion on screen said "Search not available." Fixed in 17df82a, with two QA concerns: a failed search, a pick or a clear now empties the list. Follow-up QA on 17df82a: no fails. Open concerns, left as they are: backspace below 3 characters keeps the old list until the next answer; a Name of only spaces counts as filled; `business` comes from `pick`, not from each suggestion (same behaviour).
- 2026-12-07: Done in 3c12028 (migration 0009, default office), cca0263 (Place search in the app, README, manual checklist) and 17df82a (F15); CI green. Not verified, because each needs a real key with Maps JavaScript API and Places API (New): real suggestions and their order near the office, an address lookup, the pin on the right building, and a webview console without CSP errors. Manual checklist step 7 covers them. In the user's first try, Google answered 403 to the search: a Google Cloud setting on the key, not yet resolved.
