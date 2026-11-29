$exe = 'D:\Amp\targets\floating\release\island-core.exe'
$out = 'D:\Amp\Floating\evidence-e2e\latency-core.out'
$err = 'D:\Amp\Floating\evidence-e2e\latency-core.err'
$pipe = '\\.\pipe\floating-latency'
$proc = Start-Process -FilePath $exe -ArgumentList @('--socket', $pipe, '--auto-approve-fake') -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Start-Sleep -Seconds 2
Write-Output "core_pid=$($proc.Id) pipe=$pipe"
$env:FLOATING_SOCKET = $pipe
node 'D:\Amp\Floating\scripts\latency-windows.mjs' 50 2>&1 | Tee-Object -FilePath 'D:\Amp\Floating\evidence-e2e\latency-result.txt'
Stop-Process -Id $proc.Id -ErrorAction SilentlyContinue
Write-Output "stopped core pid=$($proc.Id)"
