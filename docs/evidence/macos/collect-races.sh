#!/bin/bash
set -u
cd /Users/fenghui/Amp/Floating
OUT=docs/evidence/macos/hit-region-races.txt
PID=$(pgrep -f '^\./target/debug/floating-desktop$' | head -1)
CHROME=$(pgrep -f '^/Applications/Google Chrome.app/Contents/MacOS/Google Chrome --' | head -1)
[ -n "$CHROME" ] || CHROME=$(pgrep -f '^/Applications/Google Chrome.app/Contents/MacOS/Google Chrome$' | head -1)

{
  echo "PID=$PID CHROME_PID=$CHROME"
  echo; echo '$ swift .amp/in/windows_for_pid.swift <pid> | grep -v layer=0'; swift .amp/in/windows_for_pid.swift "$PID" | grep -v 'layer=0'
  echo; echo '# 竞态 A：从岛体外快速移入岛体，随后立刻点击“展开列表”按钮（无人工 sleep）'
  echo '$ swift .amp/in/move.swift 580 45'; swift .amp/in/move.swift 580 45
  echo '$ swift .amp/in/move.swift 620 70'; swift .amp/in/move.swift 620 70
  echo '$ swift .amp/in/raceclick.swift 620 70'; swift .amp/in/raceclick.swift 620 70
  sleep 2
  echo '$ swift .amp/in/move.swift 620 70'; swift .amp/in/move.swift 620 70 >/dev/null
  echo '$ swift .amp/in/axhit.swift 620 70  # 首击应已生效，按钮变成“收起列表”'; swift .amp/in/axhit.swift 620 70 2>/dev/null

  echo; echo '# 竞态 B：从岛体快速移出到 Chrome 地址栏，立刻点击（无人工 sleep）'
  echo '$ swift .amp/in/move.swift 620 70'; swift .amp/in/move.swift 620 70
  echo '$ swift .amp/in/move.swift 580 45'; swift .amp/in/move.swift 580 45
  echo '$ swift .amp/in/raceclick.swift 580 45'; swift .amp/in/raceclick.swift 580 45
  sleep 2
  echo '$ swift .amp/in/axhit.swift 580 45  # 命中下层 Chrome'; swift .amp/in/axhit.swift 580 45 2>/dev/null
  echo '$ swift .amp/in/move.swift 620 70'; swift .amp/in/move.swift 620 70 >/dev/null
  echo '$ swift .amp/in/axhit.swift 620 70  # 岛状态未被这次外部点击改动'; swift .amp/in/axhit.swift 620 70 2>/dev/null
  echo '$ osascript -e front'; osascript -e 'tell application "System Events" to get name of first application process whose frontmost is true'
  echo; echo '$ ps -o pid,comm -p <chrome-pid>'; ps -o pid,comm -p "$CHROME"
} > "$OUT" 2>&1
