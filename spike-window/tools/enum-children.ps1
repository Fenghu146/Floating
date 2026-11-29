Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ChildEnum {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] public static extern IntPtr Get64(IntPtr h, int idx);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
  public static string Dump(string needle) {
    var sb = new StringBuilder();
    EnumWindows((h,l) => {
      var t = new StringBuilder(512); GetWindowText(h,t,t.Capacity);
      if (t.ToString().IndexOf(needle, StringComparison.OrdinalIgnoreCase) < 0) return true;
      sb.AppendLine(String.Format("parent hwnd=0x{0:X} title={1}", h.ToInt64(), t));
      EnumChildWindows(h, (c,l2) => {
        var cls = new StringBuilder(256); GetClassName(c,cls,cls.Capacity);
        var ct = new StringBuilder(256); GetWindowText(c,ct,ct.Capacity);
        RECT r; GetWindowRect(c,out r);
        long ex = Get64(c,-20).ToInt64();
        sb.AppendLine(String.Format("  child hwnd=0x{0:X} class={1} title={2} rect={3},{4} {5}x{6} exstyle=0x{7:X} transparent={8}", c.ToInt64(), cls, ct, r.Left,r.Top,r.Right-r.Left,r.Bottom-r.Top, ex, (ex & 0x20)!=0));
        return true;
      }, IntPtr.Zero);
      return true;
    }, IntPtr.Zero);
    return sb.ToString();
  }
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
}
"@
[ChildEnum]::Dump($args[0])
