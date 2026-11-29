param([int]$Minutes = 5)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OwnerMenu {
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hWnd, uint cmd);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr hMenu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(IntPtr hMenu, uint id, StringBuilder text, int max, uint flags);
  [DllImport("user32.dll")] public static extern uint GetMenuItemID(IntPtr hMenu, int pos);
  [DllImport("user32.dll")] public static extern IntPtr GetSubMenu(IntPtr hMenu, int pos);
}
"@
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32768')
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { Write-Output 'MENU_WINDOW_MISSING'; exit 1 }
$hwnd = [IntPtr]$win.Current.NativeWindowHandle
$owner = [OwnerMenu]::GetWindow($hwnd, 4)
$hmenu = [OwnerMenu]::SendMessage($hwnd, 0x01E1, [IntPtr]::Zero, [IntPtr]::Zero)
Write-Output ("HWND={0} OWNER={1} HMENU={2}" -f $hwnd, $owner, $hmenu)
$target = "暂停 ${Minutes} 分钟"
$count = [OwnerMenu]::GetMenuItemCount($hmenu)
for ($i = 0; $i -lt $count; $i++) {
  $sb = New-Object System.Text.StringBuilder 256
  [OwnerMenu]::GetMenuStringW($hmenu, [uint32]$i, $sb, 256, 0x0400) | Out-Null
  if ($sb.ToString() -ne '暂停提醒') { continue }
  $sub = [OwnerMenu]::GetSubMenu($hmenu, $i)
  $subCount = [OwnerMenu]::GetMenuItemCount($sub)
  for ($j = 0; $j -lt $subCount; $j++) {
    $item = New-Object System.Text.StringBuilder 256
    [OwnerMenu]::GetMenuStringW($sub, [uint32]$j, $item, 256, 0x0400) | Out-Null
    if ($item.ToString() -eq $target) {
      $id = [OwnerMenu]::GetMenuItemID($sub, $j)
      [OwnerMenu]::SendMessage($owner, 0x0111, [IntPtr]$id, [IntPtr]::Zero) | Out-Null
      Write-Output ("SENT_WM_COMMAND owner={0} id={1} item={2}" -f $owner, $id, $target)
      exit 0
    }
  }
}
Write-Output "MENU_ITEM_MISSING=$target"
exit 2
