$dir = 'C:\Users\35015\.config\amp\plugins'
$original = Join-Path $dir 'orca-agent-status.ts'
$moved = Join-Path $dir 'orca-agent-status.ts.floating-moved'
$expected = 'FAAC4B0AECBFE0A2BCE911B40883ED008C0D4CCEEB8B1C895C2636BD783D418B'
$op = $args[0]
if ($op -eq 'hide') {
  if (-not (Test-Path -LiteralPath $original)) { Write-Output 'SKIP original missing'; exit 1 }
  $hash = (Get-FileHash -LiteralPath $original -Algorithm SHA256).Hash
  Write-Output "before sha256=$hash match=$($hash -eq $expected)"
  Move-Item -LiteralPath $original -Destination $moved -Force
  Write-Output "MOVED $original -> $moved"
}
if ($op -eq 'restore') {
  if (-not (Test-Path -LiteralPath $moved)) { Write-Output 'SKIP moved file missing'; exit 1 }
  Move-Item -LiteralPath $moved -Destination $original -Force
  $hash = (Get-FileHash -LiteralPath $original -Algorithm SHA256).Hash
  Write-Output "after sha256=$hash match=$($hash -eq $expected)"
}
amp plugins list
