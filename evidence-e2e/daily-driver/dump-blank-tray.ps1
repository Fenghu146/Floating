Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')
$tray = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
$all = $tray.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  if ($el.Current.ClassName -eq 'SystemTray.NormalButton' -and [string]::IsNullOrWhiteSpace($el.Current.Name)) {
    $c = $el.Current
    Write-Output ("name=[{0}] help=[{1}] item=[{2}] value=[{3}] autoId=[{4}] className={5}" -f $c.Name, $c.HelpText, $c.ItemStatus, $c.Value, $c.AutomationId, $c.ClassName)
    $props = $el.GetSupportedProperties()
    foreach ($p in $props) {
      $v = $null
      try { $v = $el.GetCurrentPropertyValue($p) } catch { continue }
      if ($null -ne $v -and "$v" -ne '') { Write-Output ("PROP {0}={1}" -f $p.ProgrammaticName, $v) }
    }
    exit 0
  }
}
Write-Output 'MISSING'
