# LunaCare

LunaCare is an open-source menstrual wellness project. It contains a native Android app for personal tracking, a development API, a Rust file inspector, and a public information page. The software is under active development and is **not ready for general use with health records**.

[Security policy](SECURITY.md) · [License](LICENSE) · [Releases](https://github.com/abrarjawadabir2/luna-care/releases)

## What is in this repository

| Path | Component | Current status |
| --- | --- | --- |
| `app/` | Kotlin and Jetpack Compose Android app with local Room storage | Development build; test on an emulator or device |
| `backend/` | TypeScript and Fastify API | Uses process memory; refuses production startup |
| `backend-rust/` | Rust file inspection worker | Separate from the HTTP API |
| `database/migrations/` | PostgreSQL schema drafts | A schema is not a deployed storage adapter |
| `web/` | Static public information page | Does not collect health records |
| `infra/` | AWS and Cloudflare infrastructure templates | Incomplete; review before any deployment |

Open pull requests may contain further Rust, Android, or infrastructure work. This README describes the default branch; check the branch before assuming a proposed feature is present.

## Run locally

Clone the repository and open its root in Android Studio. Install the JDK and Android SDK requested by Gradle. To verify the Android app from a terminal:

```sh
./gradlew testDebugUnitTest lint assembleDebug
```

On Windows, use `gradlew.bat` with the same tasks. Debug builds are for development and must not be distributed as production releases.

To run the API locally, install a compatible Node.js version, then:

```sh
cd backend
npm ci
npm run typecheck
npm test
npm run build
npm run dev
```

The default development configuration is for local testing only. Copy `backend/.env.example` to `backend/.env` if you need local overrides, and supply your own values. The API currently stores accounts and health records in memory, so restarting it loses those records. It intentionally rejects `NODE_ENV=production` until persistent storage is implemented and reviewed.

To check the existing Rust inspector:

```sh
cd backend-rust
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

Open `web/index.html` to view the public page. It does not connect to the Android app or API.

## Keys and private data

Keep `GEMINI_API_KEY`, `JWT_SECRET`, `SERVER_SECRET`, `INTERNAL_SERVICE_KEY`, database credentials, and any provider secrets **on the server only**. Supply them as runtime environment variables or through an approved secret manager. Do not put them in Android `.env` files, `BuildConfig`, resources, web assets, logs, commits, or issue descriptions. Android builds do not require backend API keys.

The AWS Terraform configuration creates an empty Secrets Manager container; it does not populate runtime credentials. Infrastructure templates are not a working production deployment. Use synthetic data for development and tests. If a real credential has been committed or embedded in a released artifact, revoke and rotate it; removing it from a new commit does not invalidate existing copies.

Release signing requires a private keystore and the CI secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_STORE_PASSWORD`, and `ANDROID_KEY_PASSWORD`. Keep the keystore out of Git. A passing build does not verify production readiness or privacy.

Report security concerns using [SECURITY.md](SECURITY.md). Avoid posting exploit details or personal health information in public issues.

## Before a health-data release

Implement and verify persistent private storage, account and recovery flows, deletion and retention, real-device testing, release signing, monitoring, and a privacy review. The existing GitHub release assets have not been verified by this README as suitable for health-data use.

LunaCare provides education and personal tracking, not diagnosis, treatment, emergency care, or contraception guarantees. Consult a qualified clinician for medical concerns.

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
