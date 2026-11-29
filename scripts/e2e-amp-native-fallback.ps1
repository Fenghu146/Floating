$workdir = "D:\Amp\scratch\floating-e2e"
$out = "D:\Amp\Floating\evidence-e2e\amp-native-fallback.out"
$err = "D:\Amp\Floating\evidence-e2e\amp-native-fallback.err"
$prompt = "Use the shell tool to run exactly: echo AMP_NATIVE_FALLBACK_OK. Then report the raw output."
$argsList = @("--execute", "`"$prompt`"", "--no-color")
$proc = Start-Process -FilePath "amp" -ArgumentList $argsList -WorkingDirectory $workdir -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Write-Output "amp_pid=$($proc.Id) prompt=$prompt"
Start-Sleep -Seconds 20
Write-Output "exited_after_20s=$($proc.HasExited)"
Write-Output "--- stdout ---"
Get-Content -LiteralPath $out -Tail 40
Write-Output "--- stderr ---"
Get-Content -LiteralPath $err -Tail 20
Write-Output "--- adapter log tail ---"
Get-Content -LiteralPath "D:\Amp\Floating\evidence-e2e\amp-adapter.log" -Tail 8
Write-Output "--- Amp UI approval-related elements ---"
& powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Amp\Floating\scripts\list-amp-ui.ps1"
