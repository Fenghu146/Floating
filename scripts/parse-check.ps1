$tokens = $null
$errors = $null
[System.Management.Automation.Language.Parser]::ParseFile($args[0], [ref]$tokens, [ref]$errors) | Out-Null
foreach ($err in $errors) {
  Write-Output "ERROR line=$($err.Extent.StartLineNumber) col=$($err.Extent.StartColumnNumber): $($err.Message)"
}
Write-Output "error_count=$($errors.Count)"
