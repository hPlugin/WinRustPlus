# WinRust+

[Русский](README.ru.md) · [Benchmarks](docs/benchmark.md) · [Contributing](CONTRIBUTING.md)

An independent fork of [HuhDept/WinRust](https://github.com/HuhDept/WinRust) for Windows 10 and 11. It includes a Rust file manager, search service, taskbar, Task Manager and other shell components.

**[Download WinRust+ 0.9.2 for Windows x64](https://github.com/2twofactorauth3-star/WinRustPlus/releases/download/v0.9.2/WinRustPlus-0.9.2-x64.exe)** · [Checksums, licenses and release notes](https://github.com/2twofactorauth3-star/WinRustPlus/releases/tag/v0.9.2)

This experimental installer is unsigned and requires administrator approval. Check that the original WinRust is not installed first.

## Getting started

1. Review the installer selection. The defaults include search, a standalone file manager, disk usage, photo viewer and settings.
2. Press **Alt+Space** to search. Allow time for the initial drive scan.
3. Launch **WinRust Explorer** from Start. The defaults keep Windows Explorer and Windows Search available.

Desktop and taskbar replacements are optional. Remove WinRust+ from Windows Settings → Apps → Installed apps.

## What changed

Version 0.9.2 restores NTFS snapshots with fewer copies and uses AVX2 on supported x64 systems for long ASCII names. The file manager prepares sort keys for frequent folders, batches updates to visible rows and adjusts the thumbnail cache and copy workers to available resources. [Performance tests and scope in Russian](docs/performance-0.9.2.md).

### Version 0.9.1

The desktop sorts only new entries when refreshing a mirrored folder. The taskbar matches windows to pinned icons in one pass. Installing it leaves PowerShell profiles untouched.

Folder search now checks ancestry and exclusions together. The first 16 path components fit on the stack. Deeper paths use a dynamic buffer. The service streams matching paths into one reply in index order. [See the implementation](plugins/rust-search/src/search/paths.rs) and [compare both versions](docs/benchmark.md).

Updates from the original WinRust channel are disabled. Until the fork has a signed release channel, use the releases published by this fork.

On a synthetic index of 100,000 files, returning 10,000 paths was 2.42–3.66× faster across three runs. Single-hit queries showed no consistent gain. [Measurements and limitations](docs/benchmark.md).

## Test without installing

Use Windows x64, Git, Rust stable 1.95+ with MSVC, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
git clone https://github.com/2twofactorauth3-star/WinRustPlus.git "WinRust+"
Set-Location -LiteralPath "WinRust+"
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'WinRustPlus-tests'
cargo test --manifest-path plugins/rust-search/Cargo.toml --release --locked --bin rs
cargo test --manifest-path plugins/rust-search/Cargo.toml --release --locked --bin rs -- compare_folder_search --ignored --nocapture
```

## Build the shell

Run `./scripts/build-plus.ps1` from the repository root in a fresh PowerShell session. It exports committed HEAD into a new directory under `%LOCALAPPDATA%\WinRustPlusBuild`, builds there and prints the installer path. Use `-Check` for Clippy and tests. Uncommitted edits are excluded. Check the 300,000,000-byte checkout limit, including Git history, with `./scripts/check-project-size.ps1`.

**Test installation in a disposable Windows VM with a snapshot.** The installer requires administrator rights and can change the shell, services, shortcuts and file associations. WinRust+ shares paths, scheduled tasks and registry keys with WinRust. Do not install them side by side. Compiling or running the search benchmark does not install the shell.

## Attribution

Based on [WinRust 222860d4](https://github.com/HuhDept/WinRust/tree/222860d4805c5ea7c497e17042aaa4cdd6796787) by Lemxy and [contributors](CONTRIBUTORS.md). You may fork, modify and redistribute under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). Retain applicable license and copyright notices.
