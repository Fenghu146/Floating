Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class DpiAware {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int n);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
  public static string Windows(string needle) {
    var sb = new System.Text.StringBuilder();
    EnumWindows((h,l) => {
      var t = new System.Text.StringBuilder(512); GetWindowText(h,t,t.Capacity);
      if (t.ToString().IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) {
        RECT r; GetWindowRect(h, out r);
        sb.AppendLine(String.Format("hwnd=0x{0:X} rect={1},{2} {3}x{4} windowDpi={5}", h.ToInt64(), r.Left,r.Top,r.Right-r.Left,r.Bottom-r.Top, GetDpiForWindow(h)));
      }
      return true;
    }, IntPtr.Zero);
    return sb.ToString();
  }
}
"@
$set = [DpiAware]::SetProcessDpiAwarenessContext([IntPtr](-4))
Write-Output "SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)=$set"
Write-Output "GetSystemMetrics(SM_CXSCREEN)=$([DpiAware]::GetSystemMetrics(0)) SM_CYSCREEN=$([DpiAware]::GetSystemMetrics(1))"
Write-Output "--- FLOATING SPIKE ---"
Write-Output ([DpiAware]::Windows('Floating Spike'))
Write-Output "--- BG_CLICK ---"
Write-Output ([DpiAware]::Windows('BG_CLICK'))
$vs = [System.Windows.Forms.SystemInformation]::VirtualScreen
Write-Output "VirtualScreen X=$($vs.X) Y=$($vs.Y) W=$($vs.Width) H=$($vs.Height)"
$bmp = New-Object System.Drawing.Bitmap($vs.Width, $vs.Height)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($vs.X, $vs.Y, 0, 0, $bmp.Size)
$out = $args[0]
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Output "screenshot=$out bytes=$((Get-Item -LiteralPath $out).Length)"
