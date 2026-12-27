$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$limit = 300000000L
$files = Get-ChildItem -LiteralPath $root -Force -File -Recurse
$size = ($files | Measure-Object -Property Length -Sum).Sum
Write-Host ("WinRust+  {0:N0} / {1:N0} bytes including .git" -f $size, $limit)
if ($size -gt $limit) {
    throw 'WinRust+ exceeds the project limit of 300 MB.'
}
