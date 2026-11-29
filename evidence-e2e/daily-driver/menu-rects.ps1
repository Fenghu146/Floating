Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class MenuRectApi {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr hMenu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(IntPtr hMenu, uint id, StringBuilder text, int max, uint flags);
  [DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr hWnd, IntPtr hMenu, uint item, out RECT rect);
}
"@
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32768')
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { Write-Output 'MENU_MISSING'; exit 1 }
$hwnd = [IntPtr]$win.Current.NativeWindowHandle
$hmenu = [MenuRectApi]::SendMessage($hwnd, 0x01E1, [IntPtr]::Zero, [IntPtr]::Zero)
$count = [MenuRectApi]::GetMenuItemCount($hmenu)
for ($i = 0; $i -lt $count; $i++) {
  $sb = New-Object System.Text.StringBuilder 256
  [MenuRectApi]::GetMenuStringW($hmenu, [uint32]$i, $sb, 256, 0x0400) | Out-Null
  $rect = New-Object MenuRectApi+RECT
  $ok = [MenuRectApi]::GetMenuItemRect($hwnd, $hmenu, [uint32]$i, [ref]$rect)
  Write-Output ("ITEM {0} ok={1} rect={2},{3},{4},{5}" -f $sb.ToString(), $ok, $rect.Left, $rect.Top, $rect.Right, $rect.Bottom)
}
