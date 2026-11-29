Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32768')
$menu = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $menu) { Write-Output 'MENU_MISSING'; exit 1 }
Write-Output 'MENU_OPEN keyboard=DOWN RIGHT DOWN ENTER'
[System.Windows.Forms.SendKeys]::SendWait('{DOWN}')
Start-Sleep -Milliseconds 200
[System.Windows.Forms.SendKeys]::SendWait('{RIGHT}')
Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait('{DOWN}')
Start-Sleep -Milliseconds 200
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
Start-Sleep -Milliseconds 800
Write-Output 'KEYS_SENT'
