# Run from a clone that includes the 0.9.1 history. Uses only synthetic names.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$src = Join-Path $root 'plugins\rust-search\src'
$lab = Join-Path ([IO.Path]::GetTempPath()) ("rs-bench-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path "$lab\index" -Force | Out-Null
Push-Location $lab
try {
    $old = git -C $root show d18d95d3:plugins/rust-search/src/index/snapshot.rs
    if ($LASTEXITCODE) { throw 'Missing baseline commit d18d95d3' }
    $old -replace 'fn (read_from|snapshot_len|write_to)', 'fn legacy_$1' |
        Set-Content index\legacy.rs -Encoding utf8
    $index = Get-Content "$src\index.rs" -Raw -Encoding utf8
    $index.Replace('mod snapshot;', 'mod snapshot; mod legacy;') | Set-Content index.rs -Encoding utf8
    Copy-Item "$src\index\snapshot.rs" index\snapshot.rs
    Copy-Item "$src\index\scan.rs" index\scan.rs
    Copy-Item "$PSScriptRoot\compat.rs" compat.rs
    rustc --test --edition=2024 -O -A dead_code compat.rs -o compat.exe
    if ($LASTEXITCODE) { throw 'Compilation failed' }
    foreach ($i in 1..5) {
        & .\compat.exe --nocapture compatible
        if ($LASTEXITCODE) { throw 'Snapshot comparison failed' }
    }
} finally {
    Pop-Location
    $resolved = (Resolve-Path -LiteralPath $lab).Path
    if ($resolved -eq [IO.Path]::GetFullPath($lab) -and (Split-Path $resolved -Leaf) -match '^rs-bench-[0-9a-f-]{36}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
