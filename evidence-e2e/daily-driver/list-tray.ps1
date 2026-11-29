Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root=[System.Windows.Automation.AutomationElement]::RootElement
$cond=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty,'Shell_TrayWnd')
$tray=$root.FindFirst([System.Windows.Automation.TreeScope]::Children,$cond)
if ($null -eq $tray) { Write-Output 'TRAY_MISSING'; exit 1 }
$all=$tray.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
foreach($el in $all){
  $n=$el.Current.Name
  if ($n -like '*Floating*' -or $el.Current.ControlType.ProgrammaticName -like '*Button*') {
    $r=$el.Current.BoundingRectangle
    Write-Output ("name={0} class={1} type={2} rect={3:N0},{4:N0},{5:N0},{6:N0}" -f $n,$el.Current.ClassName,$el.Current.ControlType.ProgrammaticName,[double]$r.X,[double]$r.Y,[double]$r.Width,[double]$r.Height)
  }
}
