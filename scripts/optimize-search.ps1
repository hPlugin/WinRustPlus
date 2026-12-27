# Called with the regular payload ready. Only replace its rs.exe if the trained build wins.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$regular = Join-Path $root 'payload\rs.exe'
$sysroot = (rustc --print sysroot).Trim()
$triple = ((rustc -vV | Select-String '^host: ').Line -split ' ')[1]
$profdata = Join-Path $sysroot "lib\rustlib\$triple\bin\llvm-profdata.exe"
if (!(Test-Path -LiteralPath $profdata)) { throw 'Install llvm-tools-preview before profiling' }
$dir = Join-Path ([IO.Path]::GetTempPath()) ("rs-pgo-" + [guid]::NewGuid())
$raw = Join-Path $dir 'raw'
$merged = Join-Path $dir 'merged.profdata'
New-Item -ItemType Directory -Path $raw -Force | Out-Null

function Measure-Search([string]$program) {
    $out = & $program --bench-synthetic
    if ($LASTEXITCODE -or "$out" -notmatch '^result=(\d+) median_us=(\d+)$') {
        throw "Unexpected benchmark result from $program ($out)"
    }
    if ($matches[1] -ne $reference) { throw 'PGO results differ from the training run' }
    [long]$matches[2]
}

Push-Location "$root\plugins\rust-search"
try {
    $exe = Join-Path $PWD 'target\release\rs.exe'
    cargo rustc --release --locked --bin rs -- "-Cprofile-generate=$raw"
    if ($LASTEXITCODE) { throw 'PGO instrumentation failed' }
    $training = & $exe --bench-synthetic
    if ($LASTEXITCODE -or "$training" -notmatch '^result=(\d+) median_us=(\d+)$') {
        throw "Training failed ($training)"
    }
    $reference = $matches[1]
    & $profdata merge -o $merged $raw
    if ($LASTEXITCODE) { throw 'Profile merge failed' }
    cargo rustc --release --locked --bin rs -- "-Cprofile-use=$merged"
    if ($LASTEXITCODE) { throw 'PGO optimization failed' }
    $base = @()
    $optimized = @()
    foreach ($i in 0..4) {
        if ($i % 2 -eq 0) { $base += Measure-Search $regular }
        $optimized += Measure-Search $exe
        if ($i % 2 -eq 1) { $base += Measure-Search $regular }
    }
    $a = ($base | Sort-Object)[2]
    $b = ($optimized | Sort-Object)[2]
    Write-Host "Search PGO: baseline_us=$a optimized_us=$b result=$reference"
    if ($b -lt $a) {
        Copy-Item -LiteralPath $exe -Destination $regular -Force
        Write-Host 'Search PGO: selected optimized binary'
    } else {
        Write-Host 'Search PGO: kept baseline binary'
    }
} finally {
    Pop-Location
    $resolved = (Resolve-Path -LiteralPath $dir).Path
    if ($resolved -eq [IO.Path]::GetFullPath($dir) -and (Split-Path $resolved -Leaf) -match '^rs-pgo-[0-9a-f-]{36}$') {
        Remove-Item -LiteralPath $resolved -Force -Recurse
    }
}
