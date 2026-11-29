Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class TrayCtxMouse {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
[TrayCtxMouse]::SetProcessDPIAware() | Out-Null
$root = [System.Windows.Automation.AutomationElement]::RootElement
$overflowCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'TopLevelWindowForOverflowXamlIsland')
$overflow = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $overflowCond)
if ($null -eq $overflow) {
  [TrayCtxMouse]::SetCursorPos(2539, 1952) | Out-Null
  [TrayCtxMouse]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
  [TrayCtxMouse]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 700
  $overflow = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $overflowCond)
}
$nameCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Floating 信息岛')
$icon = $overflow.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $nameCond)
$r = $icon.Current.BoundingRectangle
$x = [int]($r.X + $r.Width / 2)
$y = [int]($r.Y + $r.Height / 2)
[TrayCtxMouse]::SetCursorPos($x, $y) | Out-Null
[TrayCtxMouse]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero)
[TrayCtxMouse]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 700
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  $wr = $el.Current.BoundingRectangle
  if ($el.Current.ClassName -eq '#32768' -or $el.Current.Name -like '*暂停*' -or $el.Current.ClassName -like '*Menu*') {
    Write-Output ("WIN name=[{0}] class={1} rect={2},{3},{4},{5}" -f $el.Current.Name, $el.Current.ClassName, [double]$wr.X, [double]$wr.Y, [double]$wr.Width, [double]$wr.Height)
  }
}
Write-Output 'DONE'
