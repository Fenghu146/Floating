Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')
$tray = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
$all = $tray.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  if ($el.Current.ClassName -like 'SystemTray*') {
    $r = $el.Current.BoundingRectangle
    $patterns = @()
    foreach ($p in $el.GetSupportedPatterns()) { $patterns += $p.ProgrammaticName }
    Write-Output ("BTN name=[{0}] class={1} rect={2},{3},{4},{5} patterns={6}" -f $el.Current.Name, $el.Current.ClassName, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height, ($patterns -join ','))
  }
}
