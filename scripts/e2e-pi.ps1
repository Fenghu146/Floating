$workdir = 'D:\Amp\scratch\floating-e2e'
$out = 'D:\Amp\Floating\evidence-e2e\pi-run1.out'
$err = 'D:\Amp\Floating\evidence-e2e\pi-run1.err'
$prompt = 'Use the bash tool to run exactly: echo PI_E2E_OK. Then report the raw output.'
$argsList = @('--model', 'magpie/opencode-go/deepseek-v4.1-flash', '-p', "`"$prompt`"")
$proc = Start-Process -FilePath 'pi.cmd' -ArgumentList $argsList -WorkingDirectory $workdir -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
Write-Output "pi_pid=$($proc.Id) prompt=$prompt"
Start-Sleep -Seconds 8
Write-Output "pi_exited_after_8s=$($proc.HasExited)"
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\scripts\list-island-ui.ps1'
