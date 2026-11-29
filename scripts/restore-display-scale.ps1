$key = 'HKCU:\Control Panel\Desktop\WindowMetrics'
$prop = Get-ItemProperty -LiteralPath $key -Name LogPixels -ErrorAction SilentlyContinue
if ($null -ne $prop) {
  Remove-ItemProperty -LiteralPath $key -Name LogPixels -ErrorAction SilentlyContinue
  Write-Output 'REMOVED LogPixels added by the scaling probe'
} else {
  Write-Output 'SKIP LogPixels absent'
}
Write-Output "AppliedDPI=$((Get-ItemProperty -LiteralPath $key -Name AppliedDPI).AppliedDPI)"
Write-Output "LogPixels_exists=$([bool](Get-ItemProperty -LiteralPath $key -Name LogPixels -ErrorAction SilentlyContinue))"
