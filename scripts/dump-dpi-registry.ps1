$paths = @(
  'HKCU:\Control Panel\Desktop\WindowMetrics',
  'HKCU:\Control Panel\Desktop\PerMonitorSettings'
)
foreach ($p in $paths) {
  Write-Output "=== $p ==="
  Get-ItemProperty -LiteralPath $p -ErrorAction SilentlyContinue | Format-List *
  Get-ChildItem -LiteralPath $p -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Output "--- child $($_.PSChildName) ---"
    Get-ItemProperty -LiteralPath $_.PSPath | Format-List *
  }
}
