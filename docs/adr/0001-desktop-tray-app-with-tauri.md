# Desktop tray app built with Tauri

Luncher is a Tauri desktop app (macOS, Windows, Linux) that lives in the tray and launches at login. It is not a web app/PWA, and not a Slack app. The team works on laptops and wanted native OS notifications without Slack. Tauri has no server push on desktop, so notifications ("Lunch started", "Result") only fire while the app is running. Running from the tray at login is what makes them reliable.

## Considered Options

- **PWA**: one web build with Web Push on desktop browsers, but rejected in favour of a native desktop app.
- **Slack app**: rejected; the team wants native notifications only.
- **Plain windowed Tauri app**: rejected; anyone who closed the window would miss "Lunch started".

## Consequences

- The app holds a live connection to the backend and turns server events into local OS notifications.
- macOS builds need an Apple Developer account for signing and notarization, or Gatekeeper warns users. Unsigned Windows builds trigger SmartScreen.
