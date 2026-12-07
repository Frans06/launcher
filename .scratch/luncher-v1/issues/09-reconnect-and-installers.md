# 09: Reconnect and installers

Status: ready-for-human
Blocked by: 05

**What to build:** The app reconnects its WebSocket after sleep or a network failure and reloads today's Lunch, so it gets later events. CI builds installers for macOS, Windows and Linux. The macOS build is signed and notarized, and the Windows build is signed, when the credentials exist; otherwise the release notes say the build is unsigned. A manual QA checklist covers each OS.

**Seams:** none automated; manual QA.

- [ ] After sleep or a network drop, the app reconnects and shows the current Lunch.
- [x] CI produces installers for macOS, Windows and Linux.
- [x] Signing runs when credentials exist; unsigned builds are marked in release notes.
- [x] A manual QA checklist covers tray, autostart, notifications, reconnect, keychain session and install on each OS.

## Parent

[Luncher v1 spec](../spec.md)

## Comments

- Built in 08a235b..84ebe3b on main. The events listener pings after 30 s of silence, drops the connection after two silent checks or a wall-clock jump of more than two checks (sleep), gives up a connect after 5 s, and retries every 5 s. Each new connection emits `lunch-reconnected`; the Lunch tab reloads today's Lunch on it. The Worker answers WebSocket pings (checked against `wrangler dev`).
- Installers: `.github/workflows/release.yml` (tag `v*` or manual run). Manual run 47608765352 on a8cb276 built `Luncher_0.1.0_universal.dmg`, `Luncher_0.1.0_x64-setup.exe`, `Luncher_0.1.0_x64_en-US.msi`, `Luncher_0.1.0_amd64.deb` and `Luncher_0.1.0_amd64.AppImage`; no signing secrets exist, so all are unsigned and the notes script says so. Signing with real Apple or Windows credentials is untested.
- Decision: `LUNCHER_SERVER_URL` at build time sets the installed app's default server; set the repository variable before a release. Unset, the build warns and the app defaults to `http://127.0.0.1:8787`.
- Checklist: `docs/qa/manual-checklist.md`.
- QA (fresh subagent, 62ee2b6..a8cb276): passes with gaps. Fixed in 84ebe3b: a connect could hang about 75 s; a reconnect reload could overwrite a newer event.
- Waiting for a human: the first box needs the native app on real machines (checklist step 6, and the rest of the checklist on each OS). The app could not run here. Close this ticket when the checklist passes.
- Noted, not fixed: on macOS, uninstalling by dragging to the Bin may leave the login item behind.
