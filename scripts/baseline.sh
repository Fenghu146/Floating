#!/usr/bin/env bash
# Reproducible M0 baseline measurements. Numbers printed here are real readings.
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin_dir="${FLOATING_BIN_DIR:-$root/target/release}"
status=0
sample_seconds="${1:-10}"
iterations=20

printf 'COMMAND source ~/.cargo/env && cargo build --release -p floating-core -p floating-bridge -p floating-desktop\n'
printf 'COMMAND npm run build --workspace floating-desktop-ui\n'
printf 'COMMAND npm exec -- tauri build --bundles deb (from apps/desktop)\n'

printf '\nBYTES\n'
for file in \
  "$bin_dir/island-core" \
  "$bin_dir/island-bridge" \
  "$bin_dir/floating-desktop" \
  "$bin_dir/bundle/deb/Floating_0.1.0_amd64.deb"; do
  if [[ -f "$file" ]]; then
    printf '%s %s\n' "$(stat -c %s "$file")" "$file"
  else
    printf 'FAIL missing file: %s\n' "$file"
    status=1
  fi
done

sample_resource() {
  local name="$1"
  shift
  local log
  log="$(mktemp)"
  printf '\nCOMMAND %s\n' "$*"
  "$@" >/dev/null 2>"$log" || true
  printf '%s\n' "$name"
  grep -E 'Maximum resident set size|User time \(seconds\)|System time \(seconds\)|Percent of CPU this job got' "$log" || {
    printf 'FAIL no resource sample: %s\n' "$name"
    status=1
  }
  rm -f "$log"
}

core_socket="/tmp/floating-baseline-core-$$.sock"
rm -f "$core_socket"
sample_resource "CORE_IDLE_${sample_seconds}S" /usr/bin/time -v timeout -s TERM "${sample_seconds}s" env FLOATING_SOCKET="$core_socket" "$bin_dir/island-core"
rm -f "$core_socket"

printf '\nCOMMAND xvfb-run -a %s/floating-desktop (sample app + WebKit process tree)\n' "$bin_dir"
desktop_err="$(mktemp)"
xvfb-run -a "$bin_dir/floating-desktop" >/dev/null 2>"$desktop_err" &
desktop_wrapper=$!
sleep 3
find_app() {
  local parent="$1" child
  for child in $(pgrep -P "$parent" 2>/dev/null || true); do
    if [[ "$(ps -o comm= -p "$child" | tr -d ' ')" == "floating-deskto" ]]; then
      printf '%s' "$child"
      return
    fi
    find_app "$child"
  done
}
app_pid="$(find_app "$desktop_wrapper")"
if [[ -z "$app_pid" ]]; then
  printf 'FAIL desktop process did not start\n'
  cat "$desktop_err"
  status=1
else
  tree() {
    local root_pid="$1"
    printf '%s\n' "$root_pid"
    local child
    for child in $(pgrep -P "$root_pid" 2>/dev/null || true); do
      tree "$child"
    done
  }
  cpu_ticks() {
    local total=0 pid
    for pid in "$@"; do
      if [[ -r "/proc/$pid/stat" ]]; then
        local fields
        fields="$(sed 's/^[^)]*) //' "/proc/$pid/stat")"
        total=$((total + $(awk '{print $12 + $13}' <<<"$fields")))
      fi
    done
    printf '%s' "$total"
  }
  rss_kb() {
    local total=0 pid value
    for pid in "$@"; do
      value="$(awk '/^VmRSS:/ {print $2}' "/proc/$pid/status" 2>/dev/null || true)"
      total=$((total + ${value:-0}))
    done
    printf '%s' "$total"
  }
  mapfile -t tree_pids < <(tree "$app_pid" | sort -u)
  rss_start="$(rss_kb "${tree_pids[@]}")"
  cpu_start="$(cpu_ticks "${tree_pids[@]}")"
  sleep "$sample_seconds"
  mapfile -t tree_pids < <(tree "$app_pid" | sort -u)
  rss_end="$(rss_kb "${tree_pids[@]}")"
  cpu_end="$(cpu_ticks "${tree_pids[@]}")"
  hz="$(getconf CLK_TCK)"
  cpu_percent="$(awk -v d="$((cpu_end - cpu_start))" -v h="$hz" -v s="$sample_seconds" 'BEGIN {printf "%.2f", 100 * d / h / s}')"
  printf 'DESKTOP_IDLE_PIDS=%s\n' "${tree_pids[*]}"
  printf 'DESKTOP_IDLE_RSS_START_KB=%s RSS_END_KB=%s\n' "$rss_start" "$rss_end"
  printf 'DESKTOP_IDLE_CPU_TICKS=%s CPU_PERCENT=%s\n' "$((cpu_end - cpu_start))" "$cpu_percent"
fi
if [[ -n "$app_pid" ]]; then
  for pid in $(tree "$app_pid" 2>/dev/null || true); do
    kill "$pid" 2>/dev/null || true
  done
fi
kill "$desktop_wrapper" 2>/dev/null || true
wait "$desktop_wrapper" 2>/dev/null || true
rm -f "$desktop_err"

printf '\nCOMMAND event-to-snapshot latency: %s events through real socket, FLOATING_TIMING_LOG=1\n' "$iterations"
latency_socket="/tmp/floating-baseline-latency-$$.sock"
latency_log="$(mktemp)"
event_file="$(mktemp)"
rm -f "$latency_socket"
FLOATING_SOCKET="$latency_socket" FLOATING_TIMING_LOG=1 "$bin_dir/island-core" --auto-approve-fake >"$latency_log" 2>&1 &
core_pid=$!
for _ in $(seq 1 50); do
  [[ -S "$latency_socket" ]] && break
  sleep 0.1
done
if [[ ! -S "$latency_socket" ]]; then
  printf 'FAIL latency core socket did not appear\n'
  status=1
else
  for i in $(seq 1 "$iterations"); do
    ts="$(date +%s%3N)"
    jq --argjson ts "$ts" --arg id "evt_lat_$i" --arg sid "fake-lat-$i" \
      '.id=$id | .source.sessionId=$sid | .ts=$ts | .deadline=($ts + 5000)' \
      "$root/examples/fake-approval.json" >"$event_file"
    "$bin_dir/island-bridge" --source other --event "$event_file" --socket "$latency_socket" \
      --timeout-ms 2000 >/dev/null 2>&1 || {
        printf 'FAIL latency sample %s\n' "$i"
        status=1
      }
  done
fi
kill "$core_pid" 2>/dev/null || true
wait "$core_pid" 2>/dev/null || true
grep '^event_to_snapshot_us=' "$latency_log" | sort -t= -k2 -n >"$latency_log.sorted"
python3 - "$latency_log.sorted" <<'PY'
import math
import sys

values = [int(line.split("=", 1)[1]) for line in open(sys.argv[1])]
if not values:
    print("FAIL no latency samples")
    raise SystemExit(1)
values.sort()
p95 = values[math.ceil(0.95 * len(values)) - 1]
print(
    f"EVENT_TO_SNAPSHOT n={len(values)} min_us={values[0]} median_us={values[len(values)//2]} "
    f"p95_us={p95} max_us={values[-1]}"
)
PY
if [[ $? -ne 0 ]]; then status=1; fi
printf 'NOTE event_to_snapshot_us is ingest -> Core snapshot broadcast; final GPU paint is not instrumented.\n'

rm -f "$latency_socket" "$latency_log" "$latency_log.sorted" "$event_file"
exit "$status"
