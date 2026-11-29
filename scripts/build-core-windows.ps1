New-Item -ItemType Directory -Force -Path 'D:\Amp\targets\floating' | Out-Null
$env:CARGO_TARGET_DIR = 'D:\Amp\targets\floating'
$env:PATH = 'C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64;' + $env:PATH
cargo build --release --manifest-path 'D:\Amp\Floating\Cargo.toml' -p floating-core --bin island-core --features tokio/io-util 2>&1 | Tee-Object -FilePath 'D:\Amp\Floating\build-core-windows.log'
$code = $LASTEXITCODE
Write-Output "cargo exit=$code"
$exe = 'D:\Amp\targets\floating\release\island-core.exe'
if (Test-Path -LiteralPath $exe) {
  $item = Get-Item -LiteralPath $exe
  Write-Output "exe=$exe bytes=$($item.Length) sha256=$((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash)"
}
exit $code
