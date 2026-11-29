param([string]$Out = 'tray-capture.png')
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
$bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
$x = [Math]::Max(0, $bounds.Right - 600)
$y = [Math]::Max(0, $bounds.Bottom - 140)
$bitmap = New-Object System.Drawing.Bitmap(600, 140)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($x, $y, 0, 0, $bitmap.Size)
$bitmap.Save((Join-Path $PSScriptRoot $Out), [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bitmap.Dispose()
Write-Output "CAPTURE screen=$($bounds.Right)x$($bounds.Bottom) origin=$x,$y out=$Out"
