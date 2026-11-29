$dir = 'D:\Amp\Floating\spikes\window-layer\src-tauri\icons'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$out = Join-Path $dir 'icon.ico'
$header = [byte[]](0,0,1,0,1,0)
$entry = [byte[]](1,1,0,0,1,0,32,0,48,0,0,0,22,0,0,0)
$info = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($info)
$bw.Write([int]40); $bw.Write([int]1); $bw.Write([int]2)
$bw.Write([int16]1); $bw.Write([int16]32); $bw.Write([int]0)
$bw.Write([int]8); $bw.Write([int]0); $bw.Write([int]0); $bw.Write([int]0); $bw.Write([int]0)
$bw.Write([byte]0x30); $bw.Write([byte]0xC8); $bw.Write([byte]0xFF); $bw.Write([byte]0xFF)
$bw.Write([byte[]](0,0,0,0))
$bw.Flush()
$bytes = $header + $entry + $info.ToArray()
[System.IO.File]::WriteAllBytes($out, $bytes)
$item = Get-Item -LiteralPath $out
Write-Output "icon=$out bytes=$($item.Length) sha256=$((Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash)"
