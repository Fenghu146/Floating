Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '显示隐藏的图标')
$btn = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
if ($null -eq $btn) { Write-Output 'OVERFLOW_MISSING'; exit 1 }
$pattern = $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
$pattern.Invoke()
Start-Sleep -Milliseconds 1200
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  $n = $el.Current.Name
  if ($n -like '*Floating*') {
    $r = $el.Current.BoundingRectangle
    Write-Output ("FOUND name={0} class={1} type={2} rect={3},{4},{5},{6}" -f $n, $el.Current.ClassName, $el.Current.ControlType.ProgrammaticName, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
  }
}
