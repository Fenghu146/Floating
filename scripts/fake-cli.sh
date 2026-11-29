#!/usr/bin/env bash
# Simulates an AI CLI whose approval hook sends one event and synchronously
# waits for one decision. A missing decision means "native prompt".
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
event_file="${1:?usage: fake-cli.sh EVENT.json [SOCKET]}"
socket="${2:-${FLOATING_SOCKET:-/tmp/floating-e2e.sock}}"
bridge="${FLOATING_BIN_DIR:-$root/target/debug}/island-bridge"
error_file="$(mktemp)"

decision="$("$bridge" --source other --event "$event_file" --socket "$socket" --timing 2>"$error_file")"
status=$?
if [[ -n "${FLOATING_TIMING_FILE:-}" ]]; then
  grep '^elapsed_us=' "$error_file" >>"$FLOATING_TIMING_FILE" || true
fi
if [[ $status -eq 0 && -n "$decision" ]]; then
  printf '%s\n' "$decision"
else
  printf 'native-prompt\n' >&2
  cat "$error_file" >&2
  rm -f "$error_file"
  exit 2
fi
rm -f "$error_file"
