$out = 'D:\Amp\Floating\evidence-e2e\vite-stdout.log'
$err = 'D:\Amp\Floating\evidence-e2e\vite-stderr.log'
$proc = Start-Process -FilePath 'npm.cmd' -ArgumentList @('run', 'dev') -WorkingDirectory 'D:\Amp\Floating\apps\desktop' -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Start-Sleep -Seconds 6
Write-Output "vite_pid=$($proc.Id) exited=$($proc.HasExited)"
Get-Content -LiteralPath $out -Tail 10
Get-Content -LiteralPath $err -Tail 10
