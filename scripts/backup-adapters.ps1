$files = @(
  'C:\Users\35015\.config\amp\plugins\orca-agent-status.ts',
  'C:\Users\35015\.config\amp\settings.json',
  'C:\Users\35015\.pi\agent\extensions\orca-agent-status.ts',
  'C:\Users\35015\.pi\agent\settings.json'
)
foreach ($path in $files) {
  if (-not (Test-Path -LiteralPath $path)) { Write-Output "SKIP missing=$path"; continue }
  $backup = "$path.floating-backup"
  Copy-Item -LiteralPath $path -Destination $backup -Force
  $item = Get-Item -LiteralPath $backup
  Write-Output "BACKUP $backup bytes=$($item.Length) sha256=$((Get-FileHash -LiteralPath $backup -Algorithm SHA256).Hash)"
}
