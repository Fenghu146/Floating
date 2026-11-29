$exe = 'D:\Amp\targets\floating\release\floating-spike.exe'
$proc = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 4
Write-Output "spike_pid=$($proc.Id) exited=$($proc.HasExited)"
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\spikes\window-layer\tools\inspect-window.ps1' find 'Floating Spike'
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\spikes\window-layer\tools\window-tools.ps1' foreground
