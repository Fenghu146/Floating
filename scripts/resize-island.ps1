Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class WinResize {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
}
"@
$null = [WinResize]::SetProcessDpiAwarenessContext([IntPtr](-4))
$hwnd = [IntPtr][Convert]::ToInt64($args[0], 16)
$x = [int]$args[1]; $y = [int]$args[2]; $width = [int]$args[3]; $height = [int]$args[4]
$ok = [WinResize]::SetWindowPos($hwnd, [IntPtr]::Zero, $x, $y, $width, $height, 0x0040)
Write-Output "SetWindowPos hwnd=$($args[0]) rect=$x,$y ${width}x${height} ok=$ok"
