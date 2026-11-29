$amp = Join-Path $env:USERPROFILE '.config\amp\plugins\floating-island.ts'
$pi = Join-Path $env:USERPROFILE '.pi\agent\extensions\floating-island.ts'
$claude = Join-Path $env:USERPROFILE '.claude\settings.json'
Write-Output "BEFORE amp_exists=$(Test-Path -LiteralPath $amp)"
Write-Output "BEFORE pi_exists=$(Test-Path -LiteralPath $pi)"
Write-Output "BEFORE claude_bytes=$((Get-Item -LiteralPath $claude).Length) sha256=$((Get-FileHash -LiteralPath $claude -Algorithm SHA256).Hash.ToLowerInvariant())"
& 'D:\Amp\targets\floating-daily\release\island-autostart.exe' status
