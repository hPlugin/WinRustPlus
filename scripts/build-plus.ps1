param([switch]$Check)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
& "$PSScriptRoot\check-project-size.ps1"

# Upstream packaging expects fixed relative paths. Build a fresh tracked snapshot outside the repository.
$cache = Join-Path $env:LOCALAPPDATA 'WinRustPlusBuild'
$external = [IO.Path]::GetFullPath($cache)
if ($external.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase) -or $external -eq $root) {
    throw 'Choose a LOCALAPPDATA location outside the project.'
}
$build = Join-Path $external ([guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $build -Force | Out-Null
$archive = Join-Path $build 'source.tar'
git -C $root archive --format=tar --output=$archive HEAD
if ($LASTEXITCODE) { throw 'Cannot export HEAD.' }
tar.exe -xf $archive -C $build
if ($LASTEXITCODE) { throw 'Cannot unpack HEAD.' }
Remove-Item -LiteralPath $archive
Write-Host "Building committed sources in $build"
& "$build\scripts\build-all.ps1"
if ($Check) { & "$build\scripts\check.ps1" }
& "$PSScriptRoot\check-project-size.ps1"
Write-Host "WinRust+ installer at $build\target\release\plugin-launcher.exe"
