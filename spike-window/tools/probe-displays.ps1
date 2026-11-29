Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class DpiInit { [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx); }
"@
$null = [DpiInit]::SetProcessDpiAwarenessContext([IntPtr](-4))
Write-Output "SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)=True"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class DisplayProbe {
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; public POINT(int x,int y){X=x;Y=y;} }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
  public delegate bool EnumMonitorsProc(IntPtr hMonitor, IntPtr hdcMonitor, ref RECT lprcMonitor, IntPtr dwData);
  [DllImport("user32.dll")] public static extern bool EnumDisplayMonitors(IntPtr hdc, IntPtr lprcClip, EnumMonitorsProc lpfn, IntPtr dwData);
  [DllImport("shcore.dll")] public static extern int GetDpiForMonitor(IntPtr hMonitor, int dpiType, out uint dpiX, out uint dpiY);
  [DllImport("user32.dll")] public static extern int GetSystemMetricsForDpi(int nIndex, uint dpi);
  public static void Run() {
    int i = 0;
    EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr h,IntPtr dc,ref RECT r,IntPtr data) => {
      uint dx,dy; GetDpiForMonitor(h, 0, out dx, out dy);
      uint ax,ay; GetDpiForMonitor(h, 1, out ax, out ay);
      Console.WriteLine("monitor[{0}] hMonitor=0x{1:X} rect=({2},{3})-({4},{5}) effectiveDpi={6},{7} angularDpi={8},{9} scale={10}% metricsWidth={11} metricsHeight={12}",
        i++, h.ToInt64(), r.Left,r.Top,r.Right,r.Bottom, dx,dy,ax,ay, Math.Round(100.0*dx/96.0,2), GetSystemMetricsForDpi(0,dx), GetSystemMetricsForDpi(1,dy));
      return true;
    }, IntPtr.Zero);
  }
}
"@
[DisplayProbe]::Run()
foreach ($s in [System.Windows.Forms.Screen]::AllScreens) {
  Write-Output ("Screen DeviceName={0} Bounds={1} WorkingArea={2} Primary={3}" -f $s.DeviceName, $s.Bounds, $s.WorkingArea, $s.Primary)
}
$vs = [System.Windows.Forms.SystemInformation]::VirtualScreen
Write-Output "VirtualScreen X=$($vs.X) Y=$($vs.Y) Width=$($vs.Width) Height=$($vs.Height)"
