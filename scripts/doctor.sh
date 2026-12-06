#!/usr/bin/env bash
# Checks the tools the dev environment needs. Exits 1 and prints an install hint for each missing tool.
set -uo pipefail
fail=0
need() { # need <command> <install hint>
  if command -v "$1" >/dev/null 2>&1; then echo "ok      $1"; else echo "missing $1: $2"; fail=1; fi
}
need cargo   "install rustup from https://rustup.rs (rust-toolchain.toml pins the version)"
need node    "install Node 22 or later"
need npm     "comes with Node"
need bun     "install from https://bun.sh"
need openssl "install OpenSSL"
if command -v node >/dev/null 2>&1; then
  major=$(node -p 'process.versions.node.split(".")[0]')
  if [ "$major" -lt 22 ]; then echo "old     node $major: Node 22 or later is required"; fail=1; fi
fi
case ":$PATH:" in
  *":$HOME/.cargo/bin:"*) echo "ok      ~/.cargo/bin on PATH" ;;
  *) echo "missing ~/.cargo/bin on PATH: the Worker build installs worker-build there"; fail=1 ;;
esac
exit $fail
