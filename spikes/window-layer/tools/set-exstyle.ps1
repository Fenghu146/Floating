Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class ExStyle {
  [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] public static extern IntPtr Get64(IntPtr h, int idx);
  [DllImport("user32.dll", EntryPoint="SetWindowLongPtrW")] public static extern IntPtr Set64(IntPtr h, int idx, IntPtr v);
}
"@
$null = [ExStyle]::SetProcessDpiAwarenessContext 2>$null
$hwnd = [IntPtr][Convert]::ToInt64($args[0], 16)
$op = $args[1]
$before = [ExStyle]::Get64($hwnd, -20).ToInt64()
if ($op -eq 'clear-noactivate') { $after = $before -band (-bnot 0x08000000) }
if ($op -eq 'set-noactivate') { $after = $before -bor 0x08000000 }
if ($op -eq 'clear-transparent') { $after = $before -band (-bnot 0x20) }
if ($op -eq 'set-transparent') { $after = $before -bor 0x20 }
$null = [ExStyle]::Set64($hwnd, -20, [IntPtr]$after)
$now = [ExStyle]::Get64($hwnd, -20).ToInt64()
Write-Output ("exstyle before=0x{0:X} after=0x{1:X} transparent={2} noactivate={3}" -f $before, $now, ($now -band 0x20) -ne 0, ($now -band 0x08000000) -ne 0)
