$lines = Get-Content -LiteralPath $args[0]
for ($i = 0; $i -lt $lines.Count; $i++) {
  $line = $lines[$i]
  $count = ([regex]::Matches($line, '"')).Count
  Write-Output ("{0,3} q={1} {2}" -f ($i + 1), $count, $line)
}
