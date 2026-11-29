param([string]$Name)

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$root = [System.Windows.Automation.AutomationElement]::RootElement
$windowCondition = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Floating')
$window = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $windowCondition)
if ($null -eq $window) { Write-Output 'UIA_WINDOW_MISSING'; exit 1 }

$nameCondition = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $Name)
$buttons = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $nameCondition)
Write-Output "UIA_MATCHES name=$Name count=$($buttons.Count)"
if ($buttons.Count -eq 0) { exit 2 }

$button = $buttons.Item(0)
$rectangle = $button.Current.BoundingRectangle
Write-Output ("UIA_FOUND name={0} class={1} rect={2:N0},{3:N0},{4:N0},{5:N0}" -f $button.Current.Name, $button.Current.ClassName, [double]$rectangle.X, [double]$rectangle.Y, [double]$rectangle.Width, [double]$rectangle.Height)
$pattern = $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
$pattern.Invoke()
Write-Output "UIA_INVOKED name=$Name"
