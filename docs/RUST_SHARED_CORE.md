# LunaCare portable Rust cycle core

## What is implemented

The standalone `rust/lunacare-core` crate implements strict proleptic-Gregorian date validation, leap-year/date arithmetic, cycle-setting validation, an informational cycle-day estimate, a simple predicted-next-period calculation, and an estimated phase label. The crate has **no third-party runtime dependencies** and uses integer arithmetic with no timezone, network, database or OS dependencies.

The fully safe `lunacare-core` library builds as an `rlib` and includes a portable CLI. A separate **`rust/lunacare-ffi`** shim builds the C-compatible dynamic and static libraries; its contract lives in `rust/lunacare-ffi/include/lunacare_core.h`. This isolates Rust's explicitly unsafe symbol-export attributes from the `#![forbid(unsafe_code)]` pure domain crate. The shim itself uses no unsafe blocks and passes only integers, with no pointers or allocator ownership transfers.

This is **not** a fertility predictor, ovulation detector, diagnosis, or contraception tool. The calendar-based phase names are heuristics and must be presented as estimates.

## Local development

```sh
cd rust/lunacare-core
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo run --release --locked --bin lunacare-cycle -- days-between 2026-12-01 2026-12-04
cargo run --release --locked --bin lunacare-cycle -- predict 2026-11-17 28 5
cd ../lunacare-ffi
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Expected CLI results: `3` and `2026-12-15`, respectively. The CLI exits nonzero for malformed input, out-of-range dates and invalid durations.

GitHub CI builds and tests the Rust crate on actual Linux, Windows and macOS runners. A host build on macOS is not an iOS build; a host Windows build is not an Android build.

## Android compatibility and current execution path

**Android continues to use Kotlin `CycleUtils` at runtime** until a carefully reviewed native packaging and binding integration is added. That adapter now has strict date validation and avoids displaying stale/future cycle phases. It has deterministic JUnit vectors matching Rust for:
- Leap years, impossible dates and day differences
- Cycle-setting constraints and sample prediction
- End-before-start periods and stale/future recorded periods

The audited C ABI shim is a documented interface for a later platform-specific JNI or Swift wrapper. A C ABI by itself is **not** callable from Android Kotlin without a real binding, architecture-specific packaged binaries, lifecycle handling, and device/emulator tests. No JNI performance improvement is claimed in this PR.

## Performance and deployment reality

The Rust crate uses integer-only calendar arithmetic and a release profile with optimization and thin LTO. That makes it an efficient shared **candidate**, but no Kotlin-vs-Rust timing has been measured. Small calculations may be faster in Kotlin once JNI boundary overhead is counted. Benchmark measured end-to-end workloads before moving hot paths.

Cross-platform packaging requires separate work:
- Android: arm64-v8a/x86_64 (and supported additional ABIs) native libraries; verified JNI/UniFFI bindings, device tests
- iOS: Swift bindings and Xcode device/simulator builds
- Desktop: Windows/macOS/Linux native build targets, signed installers where appropriate
- Web: wasm32 target and a safe web adapter, only if actual shared functionality warrants it

The current app contains sensitive personal-health data. Do not move local Room data, expose files, enable cloud sync, or ship production signing credentials as part of native-core migration. Existing backend in-memory persistence and production readiness guards remain unchanged.

## Regression and security decisions

Inputs are strictly validated and years outside 0001..9999 are rejected. Invalid scalar C calls return explicit sentinels (`INT32_MIN` for day calculations, `0` for dates and invalid settings). No pointers, string buffers or raw medical records cross the present C ABI. `#![forbid(unsafe_code)]` is enabled. A future JNI adapter must perform proper exception handling and native library loading, and should avoid per-item calls for tiny operations.

**Do not claim LunaCare is production-ready** based on passing Rust tests. Persistent account storage, native packaging on mobile, accessibility, data preservation, and consent-based real-user testing are separate release gates.
