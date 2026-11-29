Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class OverflowMouse {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
[OverflowMouse]::SetProcessDPIAware() | Out-Null
[OverflowMouse]::SetCursorPos(2539, 1952) | Out-Null
[OverflowMouse]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
[OverflowMouse]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 900
$root = [System.Windows.Automation.AutomationElement]::RootElement
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  $r = $el.Current.BoundingRectangle
  Write-Output ("WIN name=[{0}] class={1} rect={2},{3},{4},{5}" -f $el.Current.Name, $el.Current.ClassName, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
}
