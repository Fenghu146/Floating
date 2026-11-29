Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class MenuClick {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern IntPtr GetSubMenu(IntPtr hMenu, int pos);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr hMenu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(IntPtr hMenu, uint id, StringBuilder text, int max, uint flags);
  [DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr hWnd, IntPtr hMenu, uint item, out RECT rect);
}
"@
[MenuClick]::SetProcessDPIAware() | Out-Null
function Click-At([int]$x, [int]$y) {
  [MenuClick]::SetCursorPos($x, $y) | Out-Null
  [MenuClick]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
  [MenuClick]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
}
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32768')
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { Write-Output 'MENU_MISSING'; exit 1 }
$hwnd = [IntPtr]$win.Current.NativeWindowHandle
$hmenu = [MenuClick]::SendMessage($hwnd, 0x01E1, [IntPtr]::Zero, [IntPtr]::Zero)
$rect = New-Object MenuClick+RECT
[MenuClick]::GetMenuItemRect($hwnd, $hmenu, 1, [ref]$rect) | Out-Null
$x = [int](($rect.Left + $rect.Right) / 2)
$y = [int](($rect.Top + $rect.Bottom) / 2)
Write-Output ("CLICK pause submenu x={0} y={1}" -f $x, $y)
Click-At $x $y
Start-Sleep -Milliseconds 700
$win2 = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win2) { Write-Output 'SUBMENU_MISSING'; exit 1 }
$hwnd2 = [IntPtr]$win2.Current.NativeWindowHandle
$hmenu2 = [MenuClick]::SendMessage($hwnd2, 0x01E1, [IntPtr]::Zero, [IntPtr]::Zero)
$count = [MenuClick]::GetMenuItemCount($hmenu2)
for ($i = 0; $i -lt $count; $i++) {
  $sb = New-Object System.Text.StringBuilder 256
  [MenuClick]::GetMenuStringW($hmenu2, [uint32]$i, $sb, 256, 0x0400) | Out-Null
  $r2 = New-Object MenuClick+RECT
  [MenuClick]::GetMenuItemRect($hwnd2, $hmenu2, [uint32]$i, [ref]$r2) | Out-Null
  Write-Output ("SUBITEM {0} rect={1},{2},{3},{4}" -f $sb.ToString(), $r2.Left, $r2.Top, $r2.Right, $r2.Bottom)
  if ($sb.ToString() -eq '暂停 5 分钟') {
    $cx = [int](($r2.Left + $r2.Right) / 2)
    $cy = [int](($r2.Top + $r2.Bottom) / 2)
    Write-Output ("CLICK pause5 x={0} y={1}" -f $cx, $cy)
    Click-At $cx $cy
    Start-Sleep -Milliseconds 800
    Write-Output 'CLICKED_PAUSE5'
    exit 0
  }
}
Write-Output 'PAUSE5_NOT_FOUND'
exit 2
