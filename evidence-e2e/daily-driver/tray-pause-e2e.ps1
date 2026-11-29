param([int]$Minutes = 5)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class PauseMouse {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr hMenu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(IntPtr hMenu, uint id, StringBuilder text, int max, uint flags);
  [DllImport("user32.dll")] public static extern uint GetMenuItemID(IntPtr hMenu, int pos);
  [DllImport("user32.dll")] public static extern IntPtr GetSubMenu(IntPtr hMenu, int pos);
}
"@
[PauseMouse]::SetProcessDPIAware() | Out-Null
$root = [System.Windows.Automation.AutomationElement]::RootElement
$overflowCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'TopLevelWindowForOverflowXamlIsland')
$overflow = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $overflowCond)
if ($null -eq $overflow) {
  [PauseMouse]::SetCursorPos(2539, 1952) | Out-Null
  [PauseMouse]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
  [PauseMouse]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 700
  $overflow = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $overflowCond)
}
$nameCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Floating 信息岛')
$icon = $overflow.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $nameCond)
if ($null -eq $icon) { Write-Output 'FLOATING_ICON_MISSING'; exit 1 }
$r = $icon.Current.BoundingRectangle
$x = [int]($r.X + $r.Width / 2)
$y = [int]($r.Y + $r.Height / 2)
Write-Output ("TRAY_ICON name={0} click={1},{2}" -f $icon.Current.Name, $x, $y)
[PauseMouse]::SetCursorPos($x, $y) | Out-Null
[PauseMouse]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero)
[PauseMouse]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 700
$menuCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32768')
$menuWin = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $menuCond)
if ($null -eq $menuWin) { Write-Output 'MENU_WINDOW_MISSING'; exit 1 }
$hwnd = [IntPtr]$menuWin.Current.NativeWindowHandle
$hmenu = [PauseMouse]::SendMessage($hwnd, 0x01E1, [IntPtr]::Zero, [IntPtr]::Zero)
$count = [PauseMouse]::GetMenuItemCount($hmenu)
$target = "暂停 ${Minutes} 分钟"
$done = $false
for ($i = 0; $i -lt $count; $i++) {
  $sb = New-Object System.Text.StringBuilder 256
  [PauseMouse]::GetMenuStringW($hmenu, [uint32]$i, $sb, 256, 0x0400) | Out-Null
  if ($sb.ToString() -ne '暂停提醒') { continue }
  $sub = [PauseMouse]::GetSubMenu($hmenu, $i)
  $subCount = [PauseMouse]::GetMenuItemCount($sub)
  for ($j = 0; $j -lt $subCount; $j++) {
    $item = New-Object System.Text.StringBuilder 256
    [PauseMouse]::GetMenuStringW($sub, [uint32]$j, $item, 256, 0x0400) | Out-Null
    if ($item.ToString() -eq $target) {
      $id = [PauseMouse]::GetMenuItemID($sub, $j)
      [PauseMouse]::PostMessage($hwnd, 0x0111, [IntPtr]$id, [IntPtr]::Zero) | Out-Null
      Write-Output ("TRAY_MENU_INVOKED item={0} id={1}" -f $target, $id)
      $done = $true
      break
    }
  }
}
if (-not $done) { Write-Output "MENU_ITEM_MISSING=$target"; exit 2 }
Start-Sleep -Milliseconds 800
