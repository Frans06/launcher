# Luncher

A desktop app that helps the team decide where to eat for lunch.

Each day, anyone can start a **Lunch**. Team members join as **Attendees**, and their dietary **Restrictions** filter the nominated **Places** down to **Candidates**. Attendees then approve every Candidate they'd be happy with, and the most-approved Place wins when voting closes before the **Departure time**.

## Docs

- [GLOSSARY.md](./GLOSSARY.md): the domain language. Use these terms in code, tickets and conversation.
- [docs/adr/](./docs/adr/): architecture decision records
  - [0001 Desktop tray app built with Tauri](./docs/adr/0001-desktop-tray-app-with-tauri.md)
  - [0002 Third-party BaaS with manually created accounts](./docs/adr/0002-third-party-baas-with-manually-created-accounts.md) (backend vendor superseded by 0003)
  - [0003 Rust monolith on Cloudflare in a Cargo workspace](./docs/adr/0003-rust-monolith-on-cloudflare.md)

## Before real data goes in

ADR 0003 stores team members' dietary Restrictions with an outside vendor (Cloudflare). Get sign-off from the data-policy owner first.
