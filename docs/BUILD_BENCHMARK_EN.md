# Build benchmark

> English summary of [BUILD_BENCHMARK.md](BUILD_BENCHMARK.md). This document is AI-assisted and may contain errors.

The benchmark compares clean debug builds before and after the project’s dependency and profile optimizations. Use Cargo’s timing report for a new measurement:

```bash
cargo build --locked --timings
```

The HTML report is written to `target/cargo-timings/cargo-timing.html`. Compare the same machine, toolchain, checkout state and cache condition. Do not treat a cached incremental build as a clean-build benchmark.
