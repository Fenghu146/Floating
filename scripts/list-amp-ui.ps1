Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Floating - Amp')
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { Write-Output 'Amp window not found'; exit 1 }
Write-Output "window name=$($win.Current.Name) rect=$($win.Current.BoundingRectangle)"
$all = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  $name = $el.Current.Name
  $type = $el.Current.ControlType.ProgrammaticName
  if ($name -match 'Allow|Deny|approve|permission|允许|拒绝|审批|权限|shell|echo|AMP_NATIVE') {
    Write-Output ("ui type={0} name={1} id={2}" -f $type, $name, $el.Current.AutomationId)
  }
}
