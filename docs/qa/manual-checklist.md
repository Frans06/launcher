# Manual QA checklist

Run this on each OS (macOS, Windows, Linux) with the installers from a `Release` workflow run, against a test server. Use test accounts (`@example.test`) and made-up Restrictions only. Tick each box per OS; write what failed under **Notes**.

| Step | macOS | Windows | Linux |
| --- | --- | --- | --- |
| 1. Install | [ ] | [ ] | [ ] |
| 2. Tray | [ ] | [ ] | [ ] |
| 3. Autostart | [ ] | [ ] | [ ] |
| 4. Keychain session | [ ] | [ ] | [ ] |
| 5. Notifications | [ ] | [ ] | [ ] |
| 6. Reconnect | [ ] | [ ] | [ ] |
| 7. Map | [ ] | [ ] | [ ] |
| 8. Uninstall | [ ] | [ ] | [ ] |

## Before you start

- A test server is running, and the installers were built with the repository variable `LUNCHER_SERVER_URL` set to it (with no variable, GitHub builds use the deployed Worker). Otherwise start the app with `LUNCHER_SERVER_URL=<server>` in its environment.
- Two test accounts exist (`luncher-admin create`). Use one on the machine under test and the other from a second machine or `curl` to cause events.
- Check the release notes: they say which builds are signed.

## 1. Install

- macOS: open the `.dmg` and drag Luncher to Applications. Unsigned: the first open is refused; right-click the app, choose **Open**, then **Open** again (or allow it in System Settings > Privacy & Security).
- Windows: run the `-setup.exe` (or the `.msi`). Unsigned: SmartScreen warns; choose **More info > Run anyway**.
- Linux: `sudo apt install ./Luncher_*.deb`, or `chmod +x Luncher_*.AppImage` and run it.
- Expected: the app starts with no window and a Luncher icon in the tray (menu bar on macOS).

## 2. Tray

- Left-click the tray icon: the window opens. Close the window: the app keeps running in the tray.
- Right-click the tray icon: the menu shows **Open Luncher** and **Quit**. **Open Luncher** opens the window; **Quit** ends the app and removes the icon.
- Linux: the icon needs a desktop with an AppIndicator/StatusNotifier tray (GNOME needs the AppIndicator extension).

## 3. Autostart

- Sign out of the OS (or restart) and sign in again: Luncher starts by itself, with no window, icon in the tray.
- macOS: System Settings > General > Login Items lists Luncher. Windows: Task Manager > Startup apps lists Luncher. Linux: `~/.config/autostart/` holds a Luncher entry.

## 4. Keychain session

- Sign in. Quit and start the app again: it opens signed in, with no sign-in screen.
- The session is in the OS keychain (macOS Keychain Access, Windows Credential Manager, Linux Secret Service such as GNOME Keyring), not in a file next to the app.
- Sign out: the next start shows the sign-in screen and the keychain entry is gone.
- Remove the account on the server (`luncher-admin remove`): the next request shows the sign-in screen.

## 5. Notifications

- Allow notifications when the OS asks (macOS: System Settings > Notifications > Luncher).
- With the window closed, start today's Lunch from the other account: an OS notification "Lana smells lunch" appears. Starting it yourself gives no notification.
- Vote, then wait for voting to close (10 minutes before the Departure time): every signed-in app shows a "Walkies!" (eat out) or "Food is coming!" (order in) notification naming the Place, or "No walkies today".

## 6. Reconnect

- Network drop: with the app running and signed in, turn Wi-Fi off for a minute. Meanwhile join or vote from the other account. Turn Wi-Fi on: within about 35 seconds the Lunch tab shows the change without a restart, and later events arrive live.
- Sleep: put the computer to sleep for at least two minutes while the other account changes the Lunch. Wake it: within about 35 seconds the Lunch tab shows the current Lunch, and later events (for example the Result) arrive.
- Day change: leave the app running past midnight; the Lunch tab moves to the new day.

## 7. Map

Needs a test server with `GOOGLE_MAPS_API_KEY` and `GOOGLE_MAPS_MAP_ID` set, and an office (the default office at 19 Charlotte St, or one set with `luncher-admin set-office`).

- Places tab: the Google map loads in the release build, with the Google logo and attribution. The office has a blue pin; each Place with a location has a red pin.
- Click a Place pin: its name, Walk time and Services show.
- Add a Place and click the map: a green pin marks the point and the form shows its coordinates. Save: the Place's red pin is there. Edit it, click elsewhere and save: the pin moves. Edit it, **Clear location** and save: the pin is gone and the Place stays in the list.
- Place search (needs Places API (New) on the key): in **Add Place**, type "Banh Mi Boys": the branch nearest the office comes first, each suggestion shows its address, and "Powered by Google" is under the list. Pick it: the Name fills in, a green pin sits on the right building, and the map pans to it. Type an address such as "100 Spadina Ave": the address is listed; picking it sets the pin and leaves the Name as it was. **Clear search** closes the list. Edit a Place and pick a search result: the location moves and the Name stays.
- Lunch tab with a ballot: **Show map** shows the Candidates with a location; a Candidate flagged by a Time limit has an amber pin. A Max walk filter hides the far pins too.
- Webview console (right-click > Inspect, or Safari's Develop menu on macOS): no Content Security Policy violations.
- Referrer restriction: add the app's origin (`tauri://localhost` on macOS and Linux, `http://tauri.localhost` on Windows) as a website restriction on a test key and reload. Write in **Notes** whether the map still loads; the README says to keep the key unrestricted by referrer until it does on every OS.
- Turn Wi-Fi off and start the app (or remove the key on the server): the map area says "Map not available." and the rest of each screen works.

## 8. Uninstall

- macOS: quit, then move Luncher from Applications to the Bin. Windows: Settings > Apps > Luncher > Uninstall. Linux: `sudo apt remove luncher` or delete the AppImage.
- Expected: the app no longer starts at login.

## Notes

Write the OS version, the installer file name and each failure with its steps here.
