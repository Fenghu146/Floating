$tools = 'D:\Amp\Floating\spikes\window-layer\tools'
& {
  Write-Output '=== click-through test ==='
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\inspect-window.ps1" focus 'BG_CLICK'
  Start-Sleep -Milliseconds 500
  Write-Output '--- foreground before toggle ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\window-tools.ps1" foreground
  Write-Output '--- click island Pass button at physical 1542,252 ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\window-tools.ps1" click 1542 252
  Start-Sleep -Seconds 1
  Write-Output '--- spike log after toggle ---'
  Get-Content -LiteralPath 'D:\Amp\Floating\spikes\window-layer\evidence\spike.log' -Tail 2
  Write-Output '--- island window style after toggle ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\inspect-window.ps1" find 'Floating Spike'
  Write-Output '--- click same island coordinate 1402,252 with pass-through ON ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\window-tools.ps1" click 1402 252
  Start-Sleep -Seconds 1
  Write-Output '--- foreground after click ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\window-tools.ps1" foreground
  Write-Output '--- background browser window title after click ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\inspect-window.ps1" find 'BG_CLICK'
  Write-Output '--- spike log tail ---'
  Get-Content -LiteralPath 'D:\Amp\Floating\spikes\window-layer\evidence\spike.log' -Tail 2
} | Tee-Object -FilePath 'D:\Amp\Floating\spikes\window-layer\evidence\passthrough.txt'
