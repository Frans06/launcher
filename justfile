# Luncher dev commands. Run `just` to list them.

set shell := ["bash", "-euo", "pipefail", "-c"]

# The Worker build installs and runs worker-build from ~/.cargo/bin.
export PATH := env_var("HOME") + "/.cargo/bin:" + env_var("PATH")

server := "crates/server"
ui := "crates/app/ui"

# List the commands.
default:
    @just --list

# Check tools, install dependencies, create the session secret and the local D1.
setup: doctor
    npm ci
    cd {{ui}} && bun install
    @if [ ! -f {{server}}/.dev.vars ]; then \
        echo "SESSION_SECRET=$(openssl rand -hex 32)" > {{server}}/.dev.vars; \
        echo "created {{server}}/.dev.vars"; \
    fi
    just migrate
    @echo "setup done. Next: 'just seed' once, then 'just dev'."

# Check that the required tools are installed.
doctor:
    @scripts/doctor.sh

# Apply D1 migrations to the local database.
migrate:
    cd {{server}} && npx wrangler d1 migrations apply DB --local

# Create the dev account (dev@example.test) and print its password. If it exists, reset the password.
seed email="dev@example.test" name="Dev":
    cargo run -q -p luncher-admin -- create --name "{{name}}" --email "{{email}}" --local \
      || cargo run -q -p luncher-admin -- reset-password --email "{{email}}" --local

# Delete the local D1 data and create it again.
reset-db:
    rm -rf {{server}}/.wrangler/state
    just migrate

# Start the Worker (8787), the frontend (3000) and the tray app. Ctrl-C stops all three.
dev:
    @scripts/dev.sh

# Start only the Worker with a local D1.
server:
    cd {{server}} && npx wrangler dev

# Start only the frontend dev server.
ui:
    cd {{ui}} && bun run dev

# Start only the tray app (needs `just ui` running).
app:
    cargo run -p luncher-app

# Run all native tests.
test:
    cargo test --workspace

# Run the Cloudflare smoke test.
smoke:
    npm run smoke

# Run the frontend typecheck, lint, tests and production build.
ui-check:
    cd {{ui}} && bun run typecheck && bun run lint && bun run test && bun run build

# Run the frontend tests in watch mode.
ui-test:
    cd {{ui}} && bunx vitest

# Run every check CI runs: format, tests, wasm build, smoke test, frontend and release app build.
check: ui-check
    cargo fmt --all --check
    cargo test --workspace --locked
    cargo build -p luncher-server --target wasm32-unknown-unknown
    npm run smoke
    cargo build --release --locked -p luncher-app --features custom-protocol

# Build installers into target/release/bundle for server `url`, signed with macOS `identity` or ad hoc
bundle url="http://127.0.0.1:8787" identity=(env("APPLE_SIGNING_IDENTITY", "")):
    cd {{ui}} && bun run build
    cd crates/app && {{ if identity == "" { "" } else { "APPLE_SIGNING_IDENTITY=" + quote(identity) } }} LUNCHER_SERVER_URL={{ quote(url) }} npx tauri build --features custom-protocol

# Create the self-signed macOS code-signing identity `name` in `keychain` once, for `just bundle`
signing-identity name="Luncher Local" keychain=(env("HOME") + "/Library/Keychains/login.keychain-db"):
    #!/usr/bin/env bash
    set -euo pipefail
    if security find-identity -p codesigning {{ quote(keychain) }} | grep -qF {{ quote('"' + name + '"') }}; then
        echo "The identity" {{ quote(name) }} "already exists."; exit 0
    fi
    dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
    pass=$(openssl rand -hex 16)
    openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj {{ quote("/CN=" + name) }} \
        -addext "extendedKeyUsage=critical,codeSigning" -addext "keyUsage=critical,digitalSignature" \
        -addext "basicConstraints=critical,CA:false" -keyout "$dir/key.pem" -out "$dir/cert.pem" 2>/dev/null
    openssl pkcs12 -export -legacy -inkey "$dir/key.pem" -in "$dir/cert.pem" -out "$dir/id.p12" -passout "pass:$pass" 2>/dev/null \
        || openssl pkcs12 -export -inkey "$dir/key.pem" -in "$dir/cert.pem" -out "$dir/id.p12" -passout "pass:$pass"
    security import "$dir/id.p12" -k {{ quote(keychain) }} -P "$pass" -T /usr/bin/codesign >/dev/null
    security find-identity -p codesigning {{ quote(keychain) }} | grep -F {{ quote('"' + name + '"') }}

# Run the admin CLI on the local D1, e.g. `just admin remove --email a@b.test`.
admin *args:
    cargo run -q -p luncher-admin -- {{args}} --local
