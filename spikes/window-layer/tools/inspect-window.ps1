Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class WinInspect {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr64(IntPtr h, int idx);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern void SwitchToThisWindow(IntPtr h, bool altTab);
  public static string Find(string needle) {
    var sb = new StringBuilder();
    EnumWindows((h,l) => {
      var t = new StringBuilder(512); GetWindowText(h,t,t.Capacity);
      if (t.ToString().IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) {
        uint pid; GetWindowThreadProcessId(h,out pid);
        RECT r; GetWindowRect(h,out r);
        long ex = GetWindowLongPtr64(h,-20).ToInt64();
        sb.AppendLine(String.Format("hwnd=0x{0:X} pid={1} visible={2} rect={3},{4} {5}x{6} exstyle=0x{7:X} transparent={8} noactivate={9} toolwindow={10} layered={11} topmost={12} title={13}",
          h.ToInt64(), pid, IsWindowVisible(h), r.Left,r.Top,r.Right-r.Left,r.Bottom-r.Top, ex,
          (ex & 0x20)!=0, (ex & 0x08000000)!=0, (ex & 0x80)!=0, (ex & 0x00080000)!=0, (ex & 0x8)!=0, t));
      }
      return true;
    }, IntPtr.Zero);
    return sb.ToString();
  }
  public static string Focus(string needle) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h,l) => {
      var t = new StringBuilder(512); GetWindowText(h,t,t.Capacity);
      if (t.ToString().IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) found = h;
      return true;
    }, IntPtr.Zero);
    if (found == IntPtr.Zero) return "not found: " + needle;
    SwitchToThisWindow(found, true);
    SetForegroundWindow(found);
    return "focus requested hwnd=0x" + found.ToInt64().ToString("X");
  }
}
"@
$op = $args[0]
if ($op -eq 'find') { [WinInspect]::Find($args[1]) }
if ($op -eq 'focus') { [WinInspect]::Focus($args[1]) }
