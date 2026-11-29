Add-Type @"
using System;
using System.Runtime.InteropServices;
public class ClickMouse {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
[ClickMouse]::SetProcessDPIAware() | Out-Null
[ClickMouse]::SetCursorPos(2539, 1952) | Out-Null
[ClickMouse]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
[ClickMouse]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 800
Write-Output 'CLICKED_OVERFLOW'
