$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
$url = 'file:///D:/Amp/Floating/spikes/window-layer/evidence/background.html'
$profile = 'D:\Amp\targets\floating\chrome-profile'
$argsList = @('--new-window', "--app=$url", '--window-position=400,40', '--window-size=900,600', "--user-data-dir=$profile", '--no-first-run', '--no-default-browser-check')
$proc = Start-Process -FilePath $chrome -ArgumentList $argsList -PassThru
Start-Sleep -Seconds 5
Write-Output "chrome_pid=$($proc.Id) exited=$($proc.HasExited)"
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\spikes\window-layer\tools\inspect-window.ps1' find 'BG_CLICK'
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\spikes\window-layer\tools\window-tools.ps1' foreground
