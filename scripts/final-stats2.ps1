$paths = @('D:\Amp\targets\floating\release\island-core.exe', 'D:\Amp\targets\floating\release\floating-desktop.exe')
foreach ($path in $paths) {
  $item = Get-Item -LiteralPath $path
  $hash = Get-FileHash -LiteralPath $path -Algorithm SHA256
  Write-Output "$path bytes=$($item.Length) sha256=$($hash.Hash)"
}
