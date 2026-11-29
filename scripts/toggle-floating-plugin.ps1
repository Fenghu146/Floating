$dir = 'C:\Users\35015\.config\amp\plugins'
$original = Join-Path $dir 'floating-island.ts'
$moved = Join-Path $dir 'floating-island.ts.floating-moved'
$op = $args[0]
if ($op -eq 'hide') {
  if (-not (Test-Path -LiteralPath $original)) { Write-Output 'SKIP original missing'; exit 1 }
  Move-Item -LiteralPath $original -Destination $moved -Force
  Write-Output "MOVED $original -> $moved"
}
if ($op -eq 'restore') {
  if (-not (Test-Path -LiteralPath $moved)) { Write-Output 'SKIP moved file missing'; exit 1 }
  Move-Item -LiteralPath $moved -Destination $original -Force
  Write-Output "RESTORED $original"
}
amp plugins list
