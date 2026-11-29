#!/usr/bin/env bash
# One exit status for all checks that can run in this orb.
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
status=0

run() {
  local name="$1"
  shift
  printf '\n=== CHECK %s ===\n' "$name"
  if "$@"; then
    printf 'PASS %s\n' "$name"
  else
    printf 'FAIL %s\n' "$name"
    status=1
  fi
}

run protocol-generation "$root/crates/protocol/generate.sh"
run rust-build bash -c 'source ~/.cargo/env && cargo build -p floating-core -p floating-bridge'
run rust-tests bash -c 'source ~/.cargo/env && cargo test -p floating-protocol -p floating-core -p floating-bridge'
run tauri-check bash -c 'source ~/.cargo/env && cargo check -p floating-desktop'
run ts-tests npm test
run fake-roundtrip "$root/scripts/e2e-roundtrip.sh" 50
run baseline "$root/scripts/baseline.sh" 10

printf '\nSKIP Windows/macOS native window checks: transparent always-on-top, click-through, multi-monitor DPI require those machines.\n'
printf 'SKIP Amp/Pi live hook verification: no installed Amp/Pi runtime in this orb.\n'

exit "$status"
