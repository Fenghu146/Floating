$value = [int]$args[0]
$key = 'HKCU:\Control Panel\Desktop\WindowMetrics'
$before = (Get-ItemProperty -LiteralPath $key -Name LogPixels).LogPixels
Set-ItemProperty -LiteralPath $key -Name LogPixels -Value $value
& rundll32.exe user32.dll,UpdatePerUserSystemParameters 1, True
Start-Sleep -Seconds 3
Write-Output "LogPixels before=$before requested=$value now=$((Get-ItemProperty -LiteralPath $key -Name LogPixels).LogPixels)"
powershell -NoProfile -ExecutionPolicy Bypass -File 'D:\Amp\Floating\spikes\window-layer\tools\probe-displays.ps1'
