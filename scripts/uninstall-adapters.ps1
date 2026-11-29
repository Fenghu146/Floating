# Removes only the two adapter files added by the Floating e2e test.
# Original Orca plugins and settings are never touched.

$marker = 'floating-adapter-v1'
$targets = @(
  'C:\Users\35015\.config\amp\plugins\floating-island.ts',
  'C:\Users\35015\.pi\agent\extensions\floating-island.ts'
)

foreach ($path in $targets) {
  if (-not (Test-Path -LiteralPath $path)) {
    Write-Output "SKIP missing=$path"
    continue
  }
  $content = Get-Content -LiteralPath $path -Raw
  if ($content -notlike "*$marker*") {
    Write-Output "SKIP marker absent, refusing to remove=$path"
    continue
  }
  Remove-Item -LiteralPath $path -Force
  Write-Output "REMOVED $path"
}

Write-Output '--- remaining Amp plugins ---'
amp plugins list
Write-Output '--- remaining Pi extensions ---'
dir 'C:\Users\35015\.pi\agent\extensions' | Format-Table -AutoSize
