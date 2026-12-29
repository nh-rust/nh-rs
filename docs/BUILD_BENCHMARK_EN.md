# Clean nh-rs 1.2.0 build before and after optimization

> English translation of [BUILD_BENCHMARK.md](BUILD_BENCHMARK.md). This document is AI-assisted and may contain errors.

Measurements were taken on Linux on December 26, 2026.
See the [1.8.1 audit](AUDIT-1.8.1.md#финальная-проверка-linux) for current test environments and build results (Russian).

## Debug build (`dev`)

A clean debug build took **52.61 s instead of 64.84 s**. The saving was 12.23 s (18.9%). The executable became 77.3% smaller, and the `debug/` directory became 52.3% smaller.

| Metric | Before | After | Change |
| --- | ---: | ---: | ---: |
| Build time | 64.84 s | 52.61 s | −18.9% |
| `debug/nh-rs` size | 974.51 MiB | 220.81 MiB | −77.3% |
| `debug/` directory size | 5.78 GiB | 2.75 GiB | −52.3% |
| Cargo compilation units | 874 | 847 | −27 |
| Units taken from the build cache | 0 | 0 | 0 |
| Packages in normal and build dependency graphs | 659 | 636 | −23 |

## Release build (`release`)

Across three runs, the clean release build averaged **177.05 s instead of 173.47 s** — 3.58 s (2.06%) slower. The optimized build took longer in all three pairs. `dev` settings do not affect `release`; only the dependency set changed for the release build.

| Run | Before | After | Difference |
| --- | ---: | ---: | ---: |
| 1 | 168.68 s | 171.29 s | +2.61 s |
| 2 | 173.99 s | 175.36 s | +1.37 s |
| 3 | 177.75 s | 184.51 s | +6.76 s |
| **Average** | **173.47 s** | **177.05 s** | **+3.58 s** |

Binary size and compilation-unit count were identical across runs of each variant. The `release/` directory size is the average.

| Metric | Before | After | Change |
| --- | ---: | ---: | ---: |
| `release/nh-rs` size | 46,122,960 bytes | 46,125,520 bytes | +2,560 bytes (+0.006%) |
| `release/` directory size | 2,193.86 MiB | 2,156.10 MiB | −1.72% |
| Cargo compilation units | 928 | 901 | −27 |
| Units taken from the build cache | 0 | 0 | 0 |
| Packages in normal and build dependency graphs | 659 | 636 | −23 |

## What changed

The baseline is commit `0d09dbd`. Only `Cargo.toml` and `Cargo.lock` changed in the optimized variant. The `dev` profile keeps line numbers for application stack traces and disables dependency debug information. JPEG, PNG, GIF and WebP are enabled explicitly in `image`; the AVIF encoder and its dependencies were removed from the build graph. Release-profile settings were preserved.

## Conditions and method

- Arch Linux x86-64, Rust and Cargo 1.100.0, AMD Ryzen 7 5700X (8 cores / 16 threads), 62 GiB RAM, NVMe with ext4.
- One pair of debug builds and three pairs of release builds were performed. Within each pair, builds ran sequentially from the same directory with identical sources: baseline first, optimized second. A new empty `CARGO_TARGET_DIR` was created on the same disk for every run. Crate sources were already in Cargo’s local cache.
- Time was measured with Python monotonic clocks from Cargo start until process exit. Compilation-unit counts came from `--timings`; sizes are the logical file size and `du -sb` for the profile directory.
- Release averages were calculated from the unrounded times of the three runs. The time percentage is relative to the pre-optimization average. The filesystem cache was not cleared between runs.

Run these commands from the repository root. For `dev`, use `profile=debug` without `--release`; for `release`, use `profile=release` with `--release`. Create a new directory for every build:

```bash
export CARGO_TARGET_DIR="$(mktemp -d "$PWD/target/benchmark.XXXXXX")"
profile=debug
time cargo build --locked --offline --timings -j 16 --quiet
stat -c '%s' "$CARGO_TARGET_DIR/$profile/nh-rs"
du -sb "$CARGO_TARGET_DIR/$profile"
grep -E 'Fresh units|Dirty units|Total time' "$CARGO_TARGET_DIR/cargo-timings/cargo-timing.html"
cargo tree --locked --offline -e normal,build --prefix none --format '{p}' | sed 's/ (\*)$//' | sort -u | wc -l
```

For a release build, replace the `profile` and `time cargo build` lines with:

```bash
profile=release
time cargo build --release --locked --offline --timings -j 16 --quiet
```
