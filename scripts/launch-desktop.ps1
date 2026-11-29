$exe = 'D:\Amp\targets\floating\release\floating-desktop.exe'
$out = 'D:\Amp\Floating\evidence-e2e\desktop-stdout.log'
$err = 'D:\Amp\Floating\evidence-e2e\desktop-stderr.log'
$proc = Start-Process -FilePath $exe -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Start-Sleep -Seconds 4
Write-Output "desktop_pid=$($proc.Id) exited=$($proc.HasExited) exe=$exe"
Write-Output "stdout_bytes=$((Get-Item -LiteralPath $out).Length) stderr_bytes=$((Get-Item -LiteralPath $err).Length)"
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\spikes\window-layer\tools\inspect-window.ps1' find 'Floating'
