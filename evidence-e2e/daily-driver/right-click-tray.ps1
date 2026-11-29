Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class TrayMouse {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
[TrayMouse]::SetProcessDPIAware() | Out-Null
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')
$tray = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
$all = $tray.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$target = $null
foreach ($el in $all) {
  if ($el.Current.ClassName -eq 'SystemTray.NormalButton' -and [string]::IsNullOrWhiteSpace($el.Current.Name)) {
    $target = $el
    break
  }
}
if ($null -eq $target) { Write-Output 'TRAY_ICON_MISSING'; exit 1 }
$r = $target.Current.BoundingRectangle
$x = [int]($r.X + $r.Width / 2)
$y = [int]($r.Y + $r.Height / 2)
Write-Output ("RIGHT_CLICK x={0} y={1}" -f $x, $y)
[TrayMouse]::SetCursorPos($x, $y) | Out-Null
[TrayMouse]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero)
[TrayMouse]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 900
$menus = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::MenuItem)))
foreach ($item in $menus) {
  $name = $item.Current.Name
  if ($name -match '显示|暂停|恢复|开机|退出|分钟') {
    Write-Output ("MENU name={0} class={1}" -f $name, $item.Current.ClassName)
  }
}
