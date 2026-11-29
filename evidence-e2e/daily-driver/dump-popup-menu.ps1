Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32768')
$menu = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $menu) { Write-Output 'MENU_MISSING'; exit 1 }
$all = $menu.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
Write-Output ("COUNT={0}" -f $all.Count)
foreach ($el in $all) {
  $r = $el.Current.BoundingRectangle
  $patterns = @()
  foreach ($p in $el.GetSupportedPatterns()) { $patterns += $p.ProgrammaticName }
  Write-Output ("EL name=[{0}] class={1} type={2} rect={3},{4},{5},{6} patterns={7}" -f $el.Current.Name, $el.Current.ClassName, $el.Current.ControlType.ProgrammaticName, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height, ($patterns -join ','))
}
