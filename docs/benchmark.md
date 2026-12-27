# Folder search benchmark · Поиск по папке

Measured on Windows 11 x64, Intel Core i3-12100F, Rust 1.101.0, GNU target, LLVM linker, optimized test binary with LTO disabled. Date 2026-12-27.

The comparison runs [the original path logic](../plugins/rust-search/src/search/paths/tests/baseline.rs) from [222860d4](https://github.com/HuhDept/WinRust/blob/222860d4805c5ea7c497e17042aaa4cdd6796787/plugins/rust-search/src/search.rs) and [WinRust+](../plugins/rust-search/src/search/paths.rs) inside the same process. Both use the same index, matching code, thread policy and exclusion rules. The timer includes filtering and formatting a complete reply in memory. It excludes indexing, IPC, disk reads, fallback folder walks, UI rendering and destruction of the final reply.

## Results

Each cell gives the median time in milliseconds for WinRust → WinRust+. The last column reports the range of paired speedups across three runs.

| Query | Matches | Run 1 | Run 2 | Run 3 | Speedup |
|---|---:|---:|---:|---:|---:|
| `plugin00` | 10,000 | 10.1582 → 2.7745 | 13.2063 → 5.4645 | 9.0670 → 2.7098 | 2.42–3.66× |
| `plugin00`, exclude `build` | 7,500 | 8.2064 → 2.7711 | 7.8062 → 2.4218 | 8.0613 → 2.5769 | 2.96–3.22× |
| `plugin012345` | 1 | 2.6271 → 2.2750 | 0.9425 → 0.8790 | 1.2548 → 1.2671 | 0.99–1.15× |
| `.rs` | 100,000, over limit | 14.1351 → 7.4640 | 8.1509 → 4.8882 | 6.1761 → 3.2072 | 1.67–1.93× |

На 10 000 совпадений ускорение составило 2,42–3,66 раза. Для одного результата устойчивого выигрыша нет. При превышении лимита 10 000 обе реализации возвращают пустой ответ, после чего клиент может перейти к обходу диска. Время этого обхода в таблицу не входит. По этим цифрам нельзя судить о скорости Windows в целом.

## Reproduce

From the repository root in PowerShell, with Rust and a compatible Windows toolchain installed, run the following.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'WinRustPlus-tests'
$env:CARGO_PROFILE_RELEASE_LTO = 'false'
$manifest = 'plugins/rust-search/Cargo.toml'
cargo test --manifest-path $manifest --release --locked --bin rs
1..3 | ForEach-Object {
    cargo test --manifest-path $manifest --release --locked --bin rs -- compare_folder_search --ignored --nocapture
}
```

The [fixture](../plugins/rust-search/src/search/paths/tests.rs) contains 100,000 generated file names under seven directory entries. Four warm-up pairs precede 31 timed pairs for each case. The order alternates. The test checks byte-for-byte equality before timing. Additional tests cover hard links, Unicode, incomplete indexes, missing parents, cycles, deep paths and the response limit.

The observed ranges describe this machine and synthetic workload. Exact timings depend on scheduling, toolchain and hardware. A narrow query was slightly slower in the third run. No Windows Explorer comparison was made.

## Desktop and taskbar in 0.9.1

The following local measurements isolate two operations. The timing excludes filesystem reads, window enumeration and rendering. The reference and modified implementations run against identical generated input on the same PC. The figures describe these functions only.

| Mirrored folder refresh, 5,000 names | Upstream | WinRust+ |
|---|---:|---:|
| Initial reconciliation | 148.05 ms | 2.12 ms |
| 4,900 saved entries | 81.63 ms | 0.567 ms |
| All entries saved | 92.34 ms | 0.516 ms |

The [desktop test](../plugins/rust-explorer/src/fences/mirror/order.rs) alternates both implementations and reports the median of nine pairs after a warm-up. It checks the resulting names and their order. The unit test covers 1,536 combinations of saved and current names, including Unicode, repeated names and a second refresh.

The [taskbar test](../plugins/topbar/src/pinmatch/compare.rs) matches 12,000 windows to 24 pinned entries per sample. Three runs gave medians of 2.0994 → 0.9834 ms, 2.4573 → 0.9727 ms and 1.5843 → 0.7937 ms. Each run uses four warm-ups and 21 measured pairs. The unit test compares the selected pin and the state shared between successive matches in 14,580 cases.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'WinRustPlus-tests'
cargo test --release --locked -p rust-explorer bench_mirror_refresh -- --ignored --nocapture
cargo test --release --locked -p topbar compare_pin_matching -- --ignored --nocapture
```

Эти замеры показывают время сверки имён в папках на рабочем столе и подбора значков для открытых окон. Чтение файлов, получение списка окон и отрисовка не измерялись.
