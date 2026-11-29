Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '显示隐藏的图标')
$btn = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
$btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Start-Sleep -Milliseconds 500
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
Write-Output ("COUNT={0}" -f $all.Count)
foreach ($el in $all) {
  $n = $el.Current.Name
  if ($n -like '*信息岛*' -or $n -like '*Floating*') {
    $r = $el.Current.BoundingRectangle
    Write-Output ("FOUND name=[{0}] class={1} auto={2} rect={3},{4},{5},{6}" -f $n, $el.Current.ClassName, $el.Current.AutomationId, [double]$r.X, [double]$r.Y, [double]$r.Width, [double]$r.Height)
  }
}
