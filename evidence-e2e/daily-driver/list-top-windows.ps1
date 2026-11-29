Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class MenuMouse {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
[MenuMouse]::SetProcessDPIAware() | Out-Null
$root = [System.Windows.Automation.AutomationElement]::RootElement
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  $r = $el.Current.BoundingRectangle
  Write-Output ("BEFORE name=[{0}] class={1} rect={2},{3},{4},{5}" -f $el.Current.Name, $el.Current.ClassName, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
}
Write-Output '--- RIGHT CLICK BLANK TRAY ---'
[MenuMouse]::SetCursorPos(2603, 1952) | Out-Null
[MenuMouse]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero)
[MenuMouse]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 900
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  $r = $el.Current.BoundingRectangle
  Write-Output ("AFTER name=[{0}] class={1} rect={2},{3},{4},{5}" -f $el.Current.Name, $el.Current.ClassName, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
}
