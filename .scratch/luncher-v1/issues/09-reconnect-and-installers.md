# 09: Reconnect and installers

Status: ready-for-agent
Blocked by: 05

**What to build:** The app reconnects its WebSocket after sleep or a network failure and reloads today's Lunch, so it gets later events. CI builds installers for macOS, Windows and Linux. The macOS build is signed and notarized, and the Windows build is signed, when the credentials exist; otherwise the release notes say the build is unsigned. A manual QA checklist covers each OS.

**Seams:** none automated; manual QA.

- [ ] After sleep or a network drop, the app reconnects and shows the current Lunch.
- [ ] CI produces installers for macOS, Windows and Linux.
- [ ] Signing runs when credentials exist; unsigned builds are marked in release notes.
- [ ] A manual QA checklist covers tray, autostart, notifications, reconnect, keychain session and install on each OS.

## Parent

[Luncher v1 spec](../spec.md)
