param([string]$Action = 'dump', [int]$Minutes = 5)
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class NativeMenu {
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr hMenu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(IntPtr hMenu, uint uItemID, StringBuilder text, int maxCount, uint flags);
  [DllImport("user32.dll")] public static extern uint GetMenuItemID(IntPtr hMenu, int nPos);
  [DllImport("user32.dll")] public static extern IntPtr GetSubMenu(IntPtr hMenu, int nPos);
}
"@
$hwnd = [IntPtr]::Zero
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32768')
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { Write-Output 'MENU_WINDOW_MISSING'; exit 1 }
$hwnd = [IntPtr]$win.Current.NativeWindowHandle
$hmenu = [NativeMenu]::SendMessage($hwnd, 0x01E1, [IntPtr]::Zero, [IntPtr]::Zero)
Write-Output ("HWND={0} HMENU={1}" -f $hwnd, $hmenu)
function Dump-Menu([IntPtr]$menu, [string]$prefix) {
  $count = [NativeMenu]::GetMenuItemCount($menu)
  for ($i = 0; $i -lt $count; $i++) {
    $sb = New-Object System.Text.StringBuilder 256
    [NativeMenu]::GetMenuStringW($menu, [uint32]$i, $sb, 256, 0x0400) | Out-Null
    $id = [NativeMenu]::GetMenuItemID($menu, $i)
    Write-Output ("ITEM {0}{1} id={2}" -f $prefix, $sb.ToString(), $id)
    $sub = [NativeMenu]::GetSubMenu($menu, $i)
    if ($sub -ne [IntPtr]::Zero) { Dump-Menu $sub ("{0}{1}/" -f $prefix, $sb.ToString()) }
  }
}
Dump-Menu $hmenu ''
if ($Action -eq 'pause') {
  $target = "暂停 ${Minutes} 分钟"
  $count = [NativeMenu]::GetMenuItemCount($hmenu)
  for ($i = 0; $i -lt $count; $i++) {
    $sb = New-Object System.Text.StringBuilder 256
    [NativeMenu]::GetMenuStringW($hmenu, [uint32]$i, $sb, 256, 0x0400) | Out-Null
    if ($sb.ToString() -eq '暂停提醒') {
      $sub = [NativeMenu]::GetSubMenu($hmenu, $i)
      $subCount = [NativeMenu]::GetMenuItemCount($sub)
      for ($j = 0; $j -lt $subCount; $j++) {
        $item = New-Object System.Text.StringBuilder 256
        [NativeMenu]::GetMenuStringW($sub, [uint32]$j, $item, 256, 0x0400) | Out-Null
        if ($item.ToString() -eq $target) {
          $id = [NativeMenu]::GetMenuItemID($sub, $j)
          [NativeMenu]::PostMessage($hwnd, 0x0111, [IntPtr]$id, [IntPtr]::Zero) | Out-Null
          Write-Output "INVOKED id=$id item=$target"
          exit 0
        }
      }
    }
  }
  Write-Output "MENU_ITEM_MISSING=$target"
  exit 2
}
