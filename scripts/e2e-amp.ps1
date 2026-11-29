$workdir = 'D:\Amp\scratch\floating-e2e'
$out = 'D:\Amp\Floating\evidence-e2e\amp-run1.out'
$err = 'D:\Amp\Floating\evidence-e2e\amp-run1.err'
$prompt = 'Use the shell tool to run exactly: echo AMP_E2E_OK. Then answer with the raw output.'
$argsList = @('--execute', "`"$prompt`"", '--no-color')
$proc = Start-Process -FilePath 'amp' -ArgumentList $argsList -WorkingDirectory $workdir -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Write-Output "amp_pid=$($proc.Id) prompt=$prompt"
Start-Sleep -Seconds 5
Write-Output "amp_exited_after_5s=$($proc.HasExited)"
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\scripts\list-island-ui.ps1'
