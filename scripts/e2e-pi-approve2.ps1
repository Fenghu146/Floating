$workdir = "D:\Amp\scratch\floating-e2e"
$out = "D:\Amp\Floating\evidence-e2e\pi-approve.out"
$err = "D:\Amp\Floating\evidence-e2e\pi-approve.err"
$log = "D:\Amp\Floating\evidence-e2e\pi-adapter.log"
$prompt = "Use the bash tool to run exactly: echo PI_E2E_OK. Then report the raw output."
$approveName = -join @([char]0x5141, [char]0x8BB8, [char]0x4E00, [char]0x6B21)
$expandName = -join @([char]0x5C55, [char]0x5F00, [char]0x5217, [char]0x8868)
$before = (Select-String -LiteralPath $log -Pattern "approval id=" -ErrorAction SilentlyContinue | Measure-Object).Count
$argsList = @("--model", "magpie/opencode-go/deepseek-v4.1-flash", "-p", "`"$prompt`"")
$proc = Start-Process -FilePath "pi.cmd" -ArgumentList $argsList -WorkingDirectory $workdir -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Write-Output "pi_pid=$($proc.Id) approvals_before=$before"
$clicked = $false
$expanded = $false
for ($i = 0; $i -lt 240; $i++) {
  $result = & powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Amp\Floating\spikes\window-layer\tools\invoke-button.ps1" $approveName 2>&1 | Out-String
  if ($result -match "invoked") {
    Write-Output "approval_clicked_after_ms=$($i * 500) result=$result"
    $clicked = $true
    break
  }
  if (-not $expanded) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Amp\Floating\spikes\window-layer\tools\invoke-button.ps1" $expandName | Out-Null
    $expanded = $true
  }
  Start-Sleep -Milliseconds 500
}
Write-Output "clicked=$clicked"
for ($i = 0; $i -lt 60; $i++) {
  if ($proc.HasExited) { break }
  Start-Sleep -Seconds 1
}
Write-Output "pi_exited=$($proc.HasExited)"
Write-Output "--- pi stdout ---"
Get-Content -LiteralPath $out -Tail 20
Write-Output "--- adapter log tail ---"
Get-Content -LiteralPath $log -Tail 6
