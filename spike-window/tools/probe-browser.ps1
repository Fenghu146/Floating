$key = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
if (Test-Path -LiteralPath $key) { 'WebView2 pv=' + (Get-ItemProperty -LiteralPath $key).pv } else { 'WebView2 runtime key not found' }
$paths = @(
  'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',
  'C:\Program Files\Microsoft\Edge\Application\msedge.exe',
  'C:\Program Files\Google\Chrome\Application\chrome.exe',
  'C:\Program Files (x86)\Google\Chrome\Application\chrome.exe',
  'C:\Program Files (x86)\Microsoft\EdgeWebView\Application'
)
foreach ($p in $paths) { "$p exists=$(Test-Path -LiteralPath $p)" }
foreach ($n in @('msedge','chrome')) { $c = Get-Command $n -ErrorAction SilentlyContinue; if ($c) { "command $n = $($c.Source)" } else { "command $n not found" } }
