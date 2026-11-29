param([string]$Action = 'dump', [int]$Minutes = 5)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class OverflowClick {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
[OverflowClick]::SetProcessDPIAware() | Out-Null
$root = [System.Windows.Automation.AutomationElement]::RootElement
$overflowCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'TopLevelWindowForOverflowXamlIsland')
$overflow = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $overflowCond)
if ($null -eq $overflow) {
  [OverflowClick]::SetCursorPos(2539, 1952) | Out-Null
  [OverflowClick]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
  [OverflowClick]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 700
  $overflow = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $overflowCond)
}
if ($null -eq $overflow) { Write-Output 'OVERFLOW_MISSING'; exit 1 }
$nameCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Floating 信息岛')
$icon = $overflow.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $nameCond)
if ($null -eq $icon) { Write-Output 'FLOATING_ICON_MISSING'; exit 1 }
$r = $icon.Current.BoundingRectangle
Write-Output ("ICON rect={0},{1},{2},{3}" -f [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
$icon.SetFocus()
Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait('+{F10}')
Start-Sleep -Milliseconds 900
$items = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::MenuItem)))
Write-Output ("MENU_ITEMS={0}" -f $items.Count)
foreach ($item in $items) {
  $ir = $item.Current.BoundingRectangle
  Write-Output ("MENU name=[{0}] class={1} rect={2},{3},{4},{5}" -f $item.Current.Name, $item.Current.ClassName, [double]$ir.X, [double]$ir.Y, [double]$ir.Width, [double]$ir.Height)
}
if ($Action -eq 'pause') {
  $targetName = "暂停 $Minutes 分钟"
  $target = $null
  foreach ($item in $items) { if ($item.Current.Name -eq $targetName) { $target = $item; break } }
  if ($null -eq $target) { Write-Output "MENU_ITEM_MISSING=$targetName"; exit 2 }
  $target.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
  Write-Output "INVOKED=$targetName"
}
