$tools = 'D:\Amp\Floating\spikes\window-layer\tools'
& {
  Write-Output '=== no-focus test ==='
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\inspect-window.ps1" focus 'BG_CLICK'
  Start-Sleep -Milliseconds 500
  Write-Output '--- foreground before ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\window-tools.ps1" foreground
  Write-Output '--- click island Click button at physical 1402,252 ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\window-tools.ps1" click 1402 252
  Start-Sleep -Seconds 1
  Write-Output '--- foreground after ---'
  & powershell -NoProfile -ExecutionPolicy Bypass -File "$tools\window-tools.ps1" foreground
  Write-Output '--- spike log tail ---'
  Get-Content -LiteralPath 'D:\Amp\Floating\spikes\window-layer\evidence\spike.log' -Tail 2
} | Tee-Object -FilePath 'D:\Amp\Floating\spikes\window-layer\evidence\nofocus.txt'
