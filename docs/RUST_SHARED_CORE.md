# LunaCare Rust Architecture: Cycle Core, FFI Shim, File Inspector, and PostgreSQL API

## Components

1. **`rust/lunacare-core`** (`#![forbid(unsafe_code)]`, zero runtime dependencies):
   - Strict proleptic-Gregorian `CalendarDate` validation, leap-year/date arithmetic, `CycleSettings` validation, cycle-day estimate, predicted-next-period calculation, and informational `PhaseEstimate` labels, plus the `lunacare-cycle` CLI.
   - Calendar phase labels are personal tracking heuristics, **not** ovulation detection, diagnosis, or contraception guidance.
2. **`rust/lunacare-ffi`**:
   - Standalone native library package exposing scalar C ABI symbols (`rust/lunacare-ffi/include/lunacare_core.h`) while keeping `lunacare-core` 100% free of FFI export attributes.
3. **`backend-rust`** (`file-inspector` binary worker — separate component):
   - Standalone stdin/stdout binary worker enforcing 5 MB byte limits and strict magic-byte/header validation for PNG (`IHDR` + non-zero dimensions), JPEG (non-zero marker + `SOF` segment bounds), PDF (`%PDF-` + version digit), and WebP (`RIFF` size + `WEBP` FourCC).
4. **`rust/lunacare-api`** (`#![forbid(unsafe_code)]`, Axum + `sqlx` PostgreSQL):
   - Incremental Rust HTTP API and PostgreSQL storage backend (`database/migrations/*.sql`) reusing `lunacare-core` for calendar/range validation and invoking `backend-rust/file-inspector` for authenticated upload byte inspection.
   - Implements `/healthz` and `/api/v1/*` (`auth`, `me`, `profile`, `users`, `u/:username`, `account`, `periods`, `moods`, `health/behaviour`, `journal`, `location`, `uploads/inspect`, `ai/chat`, `audit/logs`) with HS256 JWT verification against live account rows, per-user ownership checks (`403 FORBIDDEN` on cross-user access), 30-day username reservations, recursive audit sanitization over append-only PostgreSQL `audit_logs`, honest `deliveryImplemented: false` OTP/password-reset responses, honest `503 AI_SERVICE_UNAVAILABLE` without fake replies or quota burn when Gemini is unconfigured, and the production startup guard (`PRODUCTION_STORAGE_VERIFIED=true`).

## Verification Commands

```sh
# 1. Separate file-inspector worker
cargo fmt --manifest-path backend-rust/Cargo.toml --check
cargo clippy --manifest-path backend-rust/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --manifest-path backend-rust/Cargo.toml

# 2. Portable cycle core & FFI shim
cargo fmt --manifest-path rust/lunacare-core/Cargo.toml --check
cargo clippy --manifest-path rust/lunacare-core/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path rust/lunacare-core/Cargo.toml --locked

cargo fmt --manifest-path rust/lunacare-ffi/Cargo.toml --check
cargo clippy --manifest-path rust/lunacare-ffi/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path rust/lunacare-ffi/Cargo.toml --locked

# 3. Rust API + PostgreSQL storage & Fastify contract parity
cargo fmt --manifest-path rust/lunacare-api/Cargo.toml --check
cargo clippy --manifest-path rust/lunacare-api/Cargo.toml --locked --all-targets --all-features -- -D warnings
REQUIRE_POSTGRES_TESTS=1 TEST_DATABASE_ADMIN_URL=postgres://postgres@127.0.0.1:55432/postgres \
  cargo test --manifest-path rust/lunacare-api/Cargo.toml --locked
python3 scripts/test_rust_fastify_contract_parity.py
```

## Platform & Release Reality

### Private note encryption

The Rust PostgreSQL API now requires `HEALTH_ENCRYPTION_KEY` as a base64-encoded, randomly generated 32-byte key at startup. Generate one locally with `openssl rand -base64 32` and keep it in a server secret manager; never commit it or include it in Android builds. Period, behaviour and medical-journal **note fields** use versioned AES-256-GCM ciphertext in PostgreSQL with random nonces and authenticated user ID, record ID and field name. Losing this key makes those notes unreadable. Preserve it across deployments and plan a key-version migration before rotation. Legacy unversioned notes fail closed on read and require a reviewed migration; do not set `PRODUCTION_STORAGE_VERIFIED=true` until this and backups are verified. Other sensitive columns, such as symptoms, titles and profile data, remain protected by PostgreSQL access controls but are not yet application-layer encrypted. This change does not encrypt the full Room database on Android; that app encrypts selected notes and legacy journal bodies using Android Keystore.

- **Android (`app/`):** Continues running Kotlin + Jetpack Compose + Room SQLite locally (including `CycleUtils.kt` verified against `lunacare-core` parity vectors). Native JNI/UniFFI bindings and multi-ABI `jniLibs` packaging are **not** built or wired into Android yet.
- **TypeScript/Fastify (`backend/`):** Preserved intact as the reference specification for side-by-side HTTP contract and cross-user isolation tests (`scripts/test_rust_fastify_contract_parity.py`).
- **Remaining Release Blockers:** Durable encrypted object storage for uploads (public document upload remains disabled), real SMS/email OTP & password-reset provider integration, Turnstile middleware wiring on public auth routes, managed production PostgreSQL backups/TLS/pooling verification before setting `PRODUCTION_STORAGE_VERIFIED=true`, physical Android device & emulator verification, and consented human usability testing.
