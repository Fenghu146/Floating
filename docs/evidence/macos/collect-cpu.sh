#!/bin/bash
set -u
cd /Users/fenghui/Amp/Floating
LABEL="$1"
OUT="docs/evidence/macos/cpu-$LABEL.txt"
PID=$(pgrep -f '^\./target/debug/floating-desktop$' | head -1)
RAW=".amp/in/cpu-$LABEL-raw.txt"
swift .amp/in/warp.swift 100 500 >/dev/null
sleep 5

{
  echo "# $LABEL"
  echo "PID=$PID"
  echo; echo '$ ps -o %cpu,rss -p <pid>   # before 10s idle'; ps -o %cpu,rss -p "$PID"
  echo; echo '$ top -l 12 -s 1 -pid <pid> -stats cpu,mem   # 11 sampled %CPU values'; top -l 12 -s 1 -pid "$PID" -stats cpu,mem > "$RAW" 2>&1
  grep -E '^%CPU MEM' -A1 "$RAW" | grep -v '^%CPU MEM' | grep -v '^--' | awk '{print $1}' > ".amp/in/cpu-$LABEL-values.txt"
  echo '%CPU samples:'; paste -sd, ".amp/in/cpu-$LABEL-values.txt"
  echo; echo '$ ps -o %cpu,rss -p <pid>   # after 10s idle'; ps -o %cpu,rss -p "$PID"
} > "$OUT" 2>&1

python3 - "$LABEL" <<'PY'
import sys
label=sys.argv[1]
values=sorted(float(line) for line in open(f'.amp/in/cpu-{label}-values.txt') if line.strip())
mean=sum(values)/len(values)
median=values[len(values)//2]
print(f'{label}: n={len(values)} mean={mean:.2f} median={median:.2f} min={values[0]:.2f} max={values[-1]:.2f}')
PY
