$ampConfig = 'C:\Users\35015\.config\amp'
$piHome = 'C:\Users\35015\.pi'
Write-Output "AMP_CONFIG=$ampConfig exists=$(Test-Path -LiteralPath $ampConfig)"
Get-ChildItem -LiteralPath $ampConfig -Force -ErrorAction SilentlyContinue | ForEach-Object { "AMP_CONFIG_ENTRY=$($_.FullName)" }
Write-Output "PI_HOME=$piHome exists=$(Test-Path -LiteralPath $piHome)"
Get-ChildItem -LiteralPath $piHome -Force -ErrorAction SilentlyContinue | ForEach-Object { "PI_ENTRY=$($_.FullName)" }
$piAgent = Join-Path $piHome 'agent'
Write-Output "PI_AGENT=$piAgent exists=$(Test-Path -LiteralPath $piAgent)"
Get-ChildItem -LiteralPath $piAgent -Force -ErrorAction SilentlyContinue | ForEach-Object { "PI_AGENT_ENTRY=$($_.FullName)" }
$piExt = Join-Path $piAgent 'extensions'
Write-Output "PI_EXTENSIONS=$piExt exists=$(Test-Path -LiteralPath $piExt)"
$piNpm = Join-Path $piAgent 'npm\node_modules'
Write-Output "PI_NPM_MODULES=$piNpm exists=$(Test-Path -LiteralPath $piNpm)"
$settings = Join-Path $piAgent 'settings.json'
Write-Output "PI_SETTINGS=$settings exists=$(Test-Path -LiteralPath $settings)"
