Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'TopLevelWindowForOverflowXamlIsland')
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { Write-Output 'OVERFLOW_NOT_OPEN'; exit 1 }
$all = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
Write-Output ("COUNT={0}" -f $all.Count)
foreach ($el in $all) {
  $r = $el.Current.BoundingRectangle
  Write-Output ("EL name=[{0}] class={1} auto={2} rect={3},{4},{5},{6}" -f $el.Current.Name, $el.Current.ClassName, $el.Current.AutomationId, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
}
