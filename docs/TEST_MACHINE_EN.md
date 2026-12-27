# Test machine

> English summary of [TEST_MACHINE.md](TEST_MACHINE.md). This document is AI-assisted and may contain errors.

The source test-machine report records development environments and results from earlier builds. For the current source version, see [PROGRESS_EN.md](PROGRESS_EN.md).

Run the standard checks from the repository root:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo tree -d
```

Linux GUI smoke tests use `NH_RS_MOCK_API=1`.
