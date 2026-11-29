Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class WinTools {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder text, int count);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
  public static string Foreground() {
    IntPtr h = GetForegroundWindow(); uint pid; GetWindowThreadProcessId(h, out pid);
    var t = new StringBuilder(1024); GetWindowText(h, t, t.Capacity);
    var c = new StringBuilder(256); GetClassName(h, c, c.Capacity);
    string pname = "";
    try { pname = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch {}
    return string.Format("hwnd=0x{0:X} pid={1} process={2} class={3} title={4}", h.ToInt64(), pid, pname, c, t);
  }
  public static string Rect(IntPtr h) { RECT r; if (!GetWindowRect(h, out r)) return "n/a"; return string.Format("{0},{1} {2}x{3}", r.Left,r.Top,r.Right-r.Left,r.Bottom-r.Top); }
  public static void Click(int x, int y) { SetCursorPos(x,y); System.Threading.Thread.Sleep(120); mouse_event(0x0002,0,0,0,UIntPtr.Zero); System.Threading.Thread.Sleep(60); mouse_event(0x0004,0,0,0,UIntPtr.Zero); }
}
"@
$null = [WinTools]::SetProcessDpiAwarenessContext([IntPtr](-4))
if ($args[0] -eq 'foreground') { [WinTools]::Foreground(); [WinTools]::Rect([WinTools]::GetForegroundWindow()) }
if ($args[0] -eq 'click') {
  [WinTools]::Click([int]$args[1], [int]$args[2])
  $p = New-Object WinTools+POINT
  $null = [WinTools]::GetCursorPos([ref]$p)
  Write-Output "clicked requested=$($args[1]),$($args[2]) cursor=$($p.X),$($p.Y)"
}
