Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')
$tray = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
$all = $tray.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
foreach ($el in $all) {
  if ($el.Current.ClassName -eq 'SystemTray.NormalButton' -and [string]::IsNullOrWhiteSpace($el.Current.Name)) {
    $el.SetFocus()
    Start-Sleep -Milliseconds 300
    [System.Windows.Forms.SendKeys]::SendWait('+{F10}')
    Start-Sleep -Milliseconds 1000
    $items = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::MenuItem)))
    Write-Output ("MENU_ITEM_COUNT={0}" -f $items.Count)
    foreach ($item in $items) {
      $codepoints = @()
      foreach ($ch in $item.Current.Name.ToCharArray()) { $codepoints += [int][char]$ch }
      Write-Output ("MENU chars={0}" -f ($codepoints -join ','))
    }
    exit 0
  }
}
Write-Output 'TRAY_ICON_MISSING'
