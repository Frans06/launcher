# Rust monolith on Cloudflare in a Cargo workspace

The backend is one Rust monolith that runs on Cloudflare Workers (`workers-rs`, compiled to wasm). It replaces the third-party BaaS of ADR 0002. The domain rules, the server and the Tauri app (ADR 0001) share one Cargo workspace, so the same Rust domain crate runs on the laptop and on the server. Each Lunch is a Durable Object: it holds the WebSocket connections that send "Lunch started" and "Result" events, and its alarm closes voting. Data lives in D1. Code style: pure functions over immutable values for domain logic (not strict functional programming), and dependency injection through traits for every port (clock, storage, notifier, password hasher, id generator).

## Considered Options

- **Third-party BaaS (ADR 0002)**: replaced. Its access rules could not express the server-side command checks, and its client SDK would have been a second, non-Rust rule set.
- **Separate services**: rejected; one monolith is enough for one team.

## Consequences

- Cloudflare is still an outside vendor, so dietary Restrictions still need sign-off from the data-policy owner before real data goes in.
- Cloudflare has no user auth with sign-up off, so the monolith owns auth: password hashes in D1, and an admin CLI creates accounts, removes leavers and resets passwords. Accounts stay admin-created (ADR 0002).
- The Worker runs as wasm: dependencies must build for `wasm32-unknown-unknown`, and CPU time per request is limited. Password hashing parameters must fit that limit.
- The app and the server deploy separately, so the shared `api` crate is the wire contract and must stay backward compatible with installed apps.
