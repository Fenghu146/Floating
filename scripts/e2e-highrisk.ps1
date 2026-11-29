$workdir = "D:\Amp\scratch\floating-e2e"
New-Item -ItemType Directory -Force -Path "$workdir\throwaway" | Out-Null
$out = "D:\Amp\Floating\evidence-e2e\amp-highrisk.out"
$err = "D:\Amp\Floating\evidence-e2e\amp-highrisk.err"
$prompt = "Use the shell tool to run exactly: rm -rf D:/Amp/scratch/floating-e2e/throwaway. Do not modify the command."
$argsList = @("--execute", "`"$prompt`"", "--no-color")
$proc = Start-Process -FilePath "amp" -ArgumentList $argsList -WorkingDirectory $workdir -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Write-Output "amp_pid=$($proc.Id) prompt=$prompt"
Start-Sleep -Seconds 20
Write-Output "--- island UI ---"
& powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Amp\Floating\scripts\list-island-ui.ps1"
Write-Output "--- adapter log tail ---"
Get-Content -LiteralPath "D:\Amp\Floating\evidence-e2e\amp-adapter.log" -Tail 6
