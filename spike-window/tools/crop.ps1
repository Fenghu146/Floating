Add-Type -AssemblyName System.Drawing
$src = $args[0]
$out = $args[1]
$x = [int]$args[2]; $y = [int]$args[3]; $w = [int]$args[4]; $h = [int]$args[5]
$image = [System.Drawing.Image]::FromFile($src)
$crop = New-Object System.Drawing.Bitmap($w, $h)
$g = [System.Drawing.Graphics]::FromImage($crop)
$g.DrawImage($image, (New-Object System.Drawing.Rectangle(0,0,$w,$h)), (New-Object System.Drawing.Rectangle($x,$y,$w,$h)), [System.Drawing.GraphicsUnit]::Pixel)
$crop.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $crop.Dispose(); $image.Dispose()
Write-Output "crop=$out bytes=$((Get-Item -LiteralPath $out).Length)"
