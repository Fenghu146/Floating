Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Floating')
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { Write-Output 'island window not found'; exit 1 }
Write-Output "window name=$($win.Current.Name) rect=$($win.Current.BoundingRectangle)"
$all = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  $r = $el.Current.BoundingRectangle
  Write-Output ("ui type={0} name={1} id={2} rect={3:N0},{4:N0},{5:N0},{6:N0}" -f $el.Current.ControlType.ProgrammaticName, $el.Current.Name, $el.Current.AutomationId, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
}
