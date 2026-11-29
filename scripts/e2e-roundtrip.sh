#!/usr/bin/env bash
# End-to-end approval round-trip through a fake CLI and the real Rust Core.
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin_dir="${FLOATING_BIN_DIR:-$root/target/debug}"
socket="/tmp/floating-e2e-$$.sock"
iterations="${1:-50}"
core_pid=""
status=0

fail() {
  printf 'FAIL %s\n' "$1"
  status=1
}
pass() {
  printf 'PASS %s\n' "$1"
}
cleanup() {
  if [[ -n "$core_pid" ]]; then
    kill "$core_pid" 2>/dev/null || true
    wait "$core_pid" 2>/dev/null || true
  fi
  rm -f "$socket" "${timing_file:-/dev/null}"
}
trap cleanup EXIT

timing_file="$(mktemp)"
rm -f "$socket"
"$bin_dir/island-core" --auto-approve-fake --socket "$socket" >/tmp/floating-core-e2e.log 2>&1 &
core_pid=$!
for _ in $(seq 1 50); do
  [[ -S "$socket" ]] && break
  sleep 0.1
done
if [[ ! -S "$socket" ]]; then
  fail "core socket did not appear: $socket"
  cat /tmp/floating-core-e2e.log
  exit "$status"
fi

printf 'COMMAND %s\n' "$bin_dir/island-core --auto-approve-fake --socket $socket"
printf 'COMMAND FLOATING_TIMING_FILE=%s %s %s %s\n' "$timing_file" "$root/scripts/fake-cli.sh" "$root/examples/fake-approval.json" "$socket"

for i in $(seq 1 "$iterations"); do
  output="$(FLOATING_BIN_DIR="$bin_dir" FLOATING_TIMING_FILE="$timing_file" "$root/scripts/fake-cli.sh" "$root/examples/fake-approval.json" "$socket" 2>/dev/null)"
  if [[ $? -ne 0 ]]; then
    fail "iteration $i: no decision"
    continue
  fi
  outcome="$(printf '%s' "$output" | jq -r '.outcome')"
  action="$(printf '%s' "$output" | jq -r '.actionId')"
  if [[ "$outcome" != "decided" || "$action" != "allow_once" ]]; then
    fail "iteration $i: unexpected decision $outcome/$action"
  fi
done

count="$(wc -l <"$timing_file" | tr -d ' ')"
if [[ "$count" -ne "$iterations" ]]; then
  fail "timing samples $count != $iterations"
else
  pass "decisions $count/$iterations"
fi

python3 - "$timing_file" <<'PY'
import math
import sys

values = sorted(int(line.split("=", 1)[1]) for line in open(sys.argv[1]))
p95 = values[math.ceil(0.95 * len(values)) - 1]
print(
    f"SAMPLES n={len(values)} min_us={values[0]} median_us={values[len(values)//2]} "
    f"p95_us={p95} max_us={values[-1]}"
)
PY

kill "$core_pid" 2>/dev/null || true
wait "$core_pid" 2>/dev/null || true
core_pid=""

fallback_out="$(mktemp)"
fallback_err="$(mktemp)"
"$bin_dir/island-bridge" --source other --event "$root/examples/fake-approval.json" \
  --socket "$socket" --timeout-ms 300 >"$fallback_out" 2>"$fallback_err"
fallback_status=$?
printf 'COMMAND %s --source other --event %s --socket %s --timeout-ms 300\n' \
  "$bin_dir/island-bridge" "$root/examples/fake-approval.json" "$socket"
printf 'FALLBACK stdout_bytes=%s exit=%s stderr=%s\n' \
  "$(wc -c <"$fallback_out" | tr -d ' ')" "$fallback_status" "$(head -1 "$fallback_err")"
if [[ "$fallback_status" -eq 2 && ! -s "$fallback_out" ]] && grep -q FALLBACK "$fallback_err"; then
  pass "timeout fallback returns no decision"
else
  fail "timeout fallback"
fi
rm -f "$fallback_out" "$fallback_err"

rm -f "$socket"
"$bin_dir/island-core" --socket "$socket" >/tmp/floating-core-timeout.log 2>&1 &
core_pid=$!
for _ in $(seq 1 50); do
  [[ -S "$socket" ]] && break
  sleep 0.1
done
timeout_out="$(mktemp)"
timeout_err="$(mktemp)"
printf 'COMMAND %s --source other --event %s --socket %s --timeout-ms 300 (core online, no UI decision)\n' \
  "$bin_dir/island-bridge" "$root/examples/fake-approval.json" "$socket"
"$bin_dir/island-bridge" --source other --event "$root/examples/fake-approval.json" \
  --socket "$socket" --timeout-ms 300 >"$timeout_out" 2>"$timeout_err"
timeout_status=$?
printf 'TIMEOUT stdout_bytes=%s exit=%s stderr=%s\n' \
  "$(wc -c <"$timeout_out" | tr -d ' ')" "$timeout_status" "$(head -1 "$timeout_err")"
if [[ "$timeout_status" -eq 2 && ! -s "$timeout_out" ]] && grep -q FALLBACK "$timeout_err"; then
  pass "bridge timeout returns no decision"
else
  fail "bridge timeout fallback"
fi
rm -f "$timeout_out" "$timeout_err"

exit "$status"
