Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')
$tray = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
$all = $tray.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  if ($el.Current.ClassName -eq 'SystemTray.NormalButton' -and [string]::IsNullOrWhiteSpace($el.Current.Name)) {
    $r = $el.Current.BoundingRectangle
    Write-Output ("INVOKE rect={0},{1},{2},{3}" -f $r.X, $r.Y, $r.Width, $r.Height)
    $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 800
    $winCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Floating')
    $win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $winCond)
    Write-Output ("WINDOW_PRESENT={0}" -f ($null -ne $win))
    exit 0
  }
}
Write-Output 'TRAY_ICON_MISSING'
exit 1
