<p align="center">
  <img src="app/src/main/res/drawable-nodpi/luna_logo.webp" width="112" alt="Luna Care crescent and lotus logo">
</p>

<h1 align="center">Luna Care</h1>

Luna Care helps women track periods, flow, symptoms and mood on Android. A personal journal gives you space to record what changed and what you want to ask at your next appointment.

## Android interface

These [Figma previews](https://www.figma.com/design/YwPEtCnbc2tjOTblYrwVj4) use sample entries. The current Android build may look different.

| Today | Daily check-in |
| :---: | :---: |
| <img src="docs/images/today.png" width="280" alt="Today dashboard showing cycle day 12 and shortcuts to add flow, symptoms and mood"> | <img src="docs/images/check-in.png" width="280" alt="Daily check-in with light flow, fatigue and tense mood selected, plus an optional journal field"> |

## Install and open Luna Care

1. On an Android 7.0 or newer phone, visit [Releases](https://github.com/abrarjawadabir2/luna-care/releases). Expand **Assets**.
2. Look for **LunaCare.apk** in a signed release. If only debug or unsigned packages appear, wait. Version 1.6.0 has no signed release APK. The AAB and source ZIP are not phone installers.
3. Open the downloaded APK from Downloads, tap **Install**, then **Open**. Later, find Luna Care in the app drawer. If Android blocks installation, keep protections enabled and check the release notes.
4. Try a sample entry first. Until the data safeguards below are verified, avoid entering sensitive records.

For installation help, [open an issue](https://github.com/abrarjawadabir2/luna-care/issues) with the Android version and app version. Leave out personal details and health screenshots.

[Source](https://github.com/abrarjawadabir2/luna-care) · [Releases](https://github.com/abrarjawadabir2/luna-care/releases) · [Security policy](SECURITY.md) · [License](LICENSE)

## Project status

**In development. Not yet approved for general public health-data use.** The Android app uses local Room storage. The Node backend currently uses an **in-memory database**, so its authentication, usernames, journal and health-record APIs are **not production-persistent**. Production startup is deliberately blocked until a persistent, reviewed PostgreSQL adapter and deployment controls are implemented. Database migration files alone do not make that adapter functional.

The repository's earlier GitHub release contains APKs. Those assets have not been newly verified by this update as safely signed, functional production releases. Do not rely on a debug APK to protect sensitive information.

There is **no native Windows or macOS LunaCare desktop application yet**. The HTML file in `web/index.html` is a public information page, not a replacement for the Android app.

## Current components

| Component | Location | Purpose |
| --- | --- | --- |
| Android application | `app/` | Kotlin, Jetpack Compose and on-device Room tracking |
| Node backend | `backend/` | Fastify API and supporting services; development/test storage only |
| Rust worker | `backend-rust/` | Internal file-inspection component |
| Database migration drafts | `database/migrations/` | PostgreSQL schema and RLS SQL; deployment not verified |
| Public HTML site | `web/index.html` | Static landing page, no login or health-data collection |
| CI | `.github/workflows/` | Builds, lint, tests, dependency checks and security analysis |

## Getting started

Install [Git](https://git-scm.com/downloads), [Android Studio](https://developer.android.com/studio) and the JDK supported by the Gradle project using their official installers. Android Studio can install required SDK components. No Homebrew installation is required.

```bash
git clone https://github.com/abrarjawadabir2/luna-care.git
cd luna-care
```

### macOS and Linux

```sh
./gradlew testDebugUnitTest
./gradlew assembleDebug
```

### Windows (PowerShell)

```powershell
.\gradlew.bat testDebugUnitTest
.\gradlew.bat assembleDebug
```

### Android Studio

Open the repository root in Android Studio, synchronize Gradle, install the requested Android SDK, and run `app` on an emulator or a test device. The debug build uses the standard per-developer Android debug signing key; do not use that key for production releases.

### Backend development

Install a supported [Node.js LTS](https://nodejs.org/) release. Then:

```sh
cd backend
npm ci
npm run typecheck
npm test
npm run build
npm run dev
```

Create `backend/.env` from `backend/.env.example` for local testing only. **Never commit secrets.** The backend intentionally refuses `NODE_ENV=production` while storage remains in-memory.

### Rust worker

If working on the internal Rust inspector, install Rust from [rustup.rs](https://rustup.rs/), then run:

```sh
cd backend-rust
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

### Public HTML page

`web/index.html` is a dependency-free informational webpage. Open it directly in a browser or publish it with a static web host. It is not connected to user profiles, period records or the backend.

## Developer agent tooling (optional)

LunaCare does not bundle ECC into the application. Developers who use Antigravity can review [affaan-m/ECC](https://github.com/affaan-m/ECC) and optionally run `scripts/setup-ecc.sh` on macOS/Linux or `scripts/setup-ecc.ps1` on Windows. Both invoke the pinned `ecc-universal@2.2.3` minimal Antigravity setup. This is **not** part of runtime installation, CI, or app release builds. Review third-party scripts before running them.

### Optional local document-to-Markdown CLI (MarkItDown)

For converting approved, nonsensitive local developer or educational documents (`.pdf`, `.docx`, `.pptx`, `.xlsx`) into sanitized Markdown without bundling Python into the Android APK or production backend, see [docs/MARKITDOWN_INTEGRATION.md](docs/MARKITDOWN_INTEGRATION.md):

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r scripts/requirements-markitdown.txt
.venv/bin/python -m unittest discover -s scripts -p 'test_convert_document.py' -v
```

## Android release signing

A publishable Android release requires a private keystore, verified release signing, successful checks, privacy review and a production-ready data architecture. Tag-triggered release CI expects the GitHub Actions secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_STORE_PASSWORD` and `ANDROID_KEY_PASSWORD`. The private keystore must contain the alias `upload`. No real credentials or signing files belong in Git.

Do not treat a generated but unsigned `app-release.apk` as a distributable installer.

## Security and privacy

Health data is sensitive. Use synthetic information when testing. Never put passwords, OTP values, service-role keys or private medical notes in public repositories, analytics, logs or agent prompts. Production services must enforce authentication, authorization, rate limits, private storage, retention and backups; the current backend does **not** meet all release requirements.

Please follow [SECURITY.md](SECURITY.md) when reporting issues. Do not disclose exploitable details in public issues before a fix is available.

## Medical disclaimer

LunaCare is for education and personal wellness tracking. It cannot diagnose, prescribe, provide emergency care, or guarantee pregnancy or contraception outcomes. Seek a qualified clinician for medical concerns.

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
