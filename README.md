# Luna Care

**Women's health and menstrual wellness application for Android — built with Kotlin, Jetpack Compose, Room, and Rust.**

[![CI/CD Pipeline](https://github.com/abrarjawadabir2/luna-care/actions/workflows/ci.yml/badge.svg)](https://github.com/abrarjawadabir2/luna-care/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/abrarjawadabir2/luna-care)](https://github.com/abrarjawadabir2/luna-care/releases)
[![Downloads](https://img.shields.io/github/downloads/abrarjawadabir2/luna-care/total)](https://github.com/abrarjawadabir2/luna-care/releases)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Android 7.0+ (API 24+)](https://img.shields.io/badge/Android-7.0%2B%20(API%2024%2B)-3DDC84.svg)](app/build.gradle.kts)

[Download APK (GitHub Releases)](https://github.com/abrarjawadabir2/luna-care/releases) · [About & Public Page](web/index.html) · [Security Policy](SECURITY.md) · [Apache 2.0 License](LICENSE)

---

## Overview

**Luna Care** helps women understand their menstrual cycles, track daily symptoms, mood, pain, sleep, and hydration, maintain a private personal health journal, and read clear, evidence-aligned reproductive health education.

Privacy and security are foundational engineering requirements throughout the application: core tracking works offline on your Android device with local Room storage, encrypted sensitive notes, optional PIN lock, and zero ad-tech tracking.

> **Medical Disclaimer:** Luna Care is for personal wellness tracking and educational reference only. Cycle and ovulation dates are statistical estimates — never a medical diagnosis, treatment plan, or guaranteed method of contraception. Seek a qualified clinician for medical concerns or urgent symptoms.

---

## Features

- **Cycle & Period Tracking:** Log period start/end dates, flow intensity, and cycle history with statistical estimates for your next period and ovulation window.
- **Daily Check-ins:** Track symptoms (cramps, fatigue, bloating, and more), mood, pain severity (0–10), sleep duration/quality, stress, and hydration.
- **Personal Health & Medical Journal:** Record appointment questions, symptom histories, medications taken, and export a readable plain-text health summary directly from your device.
- **Health Statistics:** Review cycle averages, most frequent symptoms, mood patterns, and daily check-in trends.
- **Medication & Wellness Reminders:** Customisable local reminders for periods, medications, mood check-ins, and menstrual cup care.
- **Women's Health Education:** Plain-language guides covering cycle phases, menstrual cup care, PCOS awareness, PMS and PMDD education, and urgent care warning signs.
- **Optional Partner Support Mode:** Consent-first support guidance for partners and family members.
- **Offline-First & Accessible Design:** Material Design 3 with soft rose, lavender, and neutral healthcare tones, light and dark themes, 48dp+ touch targets, and reduced-motion support.

---

## Install Luna Care on Android

### System Requirements
- **OS:** Android 7.0 (API 24) or newer (tested for modern devices including Samsung Galaxy S22+ / Android 14–16)
- **Storage:** At least 150 MB of free space

### Installation Steps
1. Open the official [Luna Care Releases](https://github.com/abrarjawadabir2/luna-care/releases) page on your Android phone.
2. Select the latest verified **signed** Android release and expand **Assets**.
3. Download **`LunaCare.apk`** (you may also verify its hash against `SHA256SUMS.txt`).
   - *Note:* If only debug or unsigned packages appear for a development build, wait for a signed release. `.aab` bundles and source ZIP archives are for developers, not direct phone installs.
4. Open the downloaded `LunaCare.apk` from your **Downloads** folder.
5. Tap **Install**.
6. Tap **Open** (or launch **Luna Care** from your app drawer).
7. Complete personal onboarding (choose Self-Tracking, Support Mode, or Education-Only).
8. Start tracking your cycle, symptoms, and journal.

> Always keep Android security protections enabled. Never disable Android Play Protect or bypass security warnings to install an unverified package.

### Troubleshooting
- **Installation failure:** Verify you downloaded `LunaCare.apk` from a signed release (not `.aab` or source ZIP) and that your phone runs Android 7.0+.
- **Unsupported Android version:** Luna Care requires Android 7.0 (API 24) or higher.
- **Conflicting application signatures:** If you previously installed a debug build, export any notes you want to keep, uninstall the debug build, and install the official signed `LunaCare.apk`.
- **Insufficient storage:** Free at least 150 MB of internal storage and retry.
- **Application crashes:** Update to the latest signed release. If the issue persists, open a [GitHub Issue](https://github.com/abrarjawadabir2/luna-care/issues) with your Android version and app version — never include personal health records or screenshots containing private data.
- **Login or PIN problems:** Local PIN lock can be reset by clearing app storage in Android Settings → Apps → Luna Care (note: clearing app storage deletes local on-device records).
- **Notification permissions:** On Android 13+, grant notification access in Android Settings → Apps → Luna Care → Notifications.
- **Application updates:** Install newer signed `LunaCare.apk` releases from GitHub Releases directly over your existing signed install to preserve local records.

---

## Architecture & Technology Stack

| Component | Location | Stack & Role |
| --- | --- | --- |
| **Android App** | `app/` | Kotlin, Jetpack Compose, Material Design 3, Room SQLite, DataStore, Coroutines |
| **Portable Rust Core & FFI** | `rust/lunacare-core/`, `rust/lunacare-ffi/` | Deterministic calendar/cycle math and audited C ABI |
| **Rust HTTP API & PostgreSQL** | `rust/lunacare-api/`, `database/migrations/` | Axum, SQLx, PostgreSQL with Row-Level Security (RLS) migrations, auth, rate limiting, and audit logs |
| **Rust File Inspector** | `backend-rust/` | Hardened magic-byte file verification worker with strict resource limits |
| **Reference TypeScript Backend** | `backend/` | Fastify + TypeScript reference backend (development/test contract parity; production startup intentionally blocked while in-memory) |
| **Public Information Page** | `web/index.html` | Static, dependency-free responsive HTML page (up to 1280px desktop width, zero tracking) |
| **CI/CD & Security** | `.github/workflows/` | Android Lint, Unit Tests, Rust & Postgres contract parity, OSV-Scanner, CodeQL, signed release drafts |

---

## Building From Source

### Prerequisites
- [Git](https://git-scm.com/downloads)
- [Android Studio](https://developer.android.com/studio) & JDK 17
- [Node.js LTS](https://nodejs.org/) (for backend reference tests)
- [Rust](https://rustup.rs/) (for `lunacare-core`, `lunacare-ffi`, `lunacare-api`, and `backend-rust`)

### Android
```sh
git clone https://github.com/abrarjawadabir2/luna-care.git
cd luna-care
./gradlew testDebugUnitTest
./gradlew assembleDebug
```

### Rust Core, FFI & API
```sh
cargo test --manifest-path rust/lunacare-core/Cargo.toml --locked
cargo test --manifest-path rust/lunacare-ffi/Cargo.toml --locked
cargo test --manifest-path backend-rust/Cargo.toml --locked
cargo test --manifest-path rust/lunacare-api/Cargo.toml --locked
```

### Reference Backend (Node/TypeScript)
```sh
cd backend
npm ci
npm run typecheck
npm test
npm run build
```

---

## Android Release Signing

Production Android releases are built on `v*` tags in GitHub Actions using repository secrets:
- `ANDROID_KEYSTORE_BASE64` (base64-encoded `.jks` keystore containing key alias `upload`)
- `ANDROID_STORE_PASSWORD`
- `ANDROID_KEY_PASSWORD`

The release workflow builds `app-release.apk` and `app-release.aab`, verifies the APK signature with Android `apksigner`, generates `SHA256SUMS.txt`, and creates a **draft GitHub Release** for human review before publication. Never commit keystores or signing passwords to Git.

---

## Frequently Asked Questions

- **Does Luna Care work offline?** Yes. Cycle logging, daily check-ins, journal notes, statistics, and educational content work offline on your Android device.
- **Are cycle and ovulation predictions guaranteed?** No. Cycles naturally vary; all predictions are estimates only and must not be used as contraception or medical diagnosis.
- **Is there a Windows or macOS desktop app?** Not currently. Luna Care is built for Android, alongside the static informational webpage in `web/index.html`.

---

## Release History

- **v1.6.0:** Aligned Material 3 design system with Figma tokens, added Splash, Health Statistics & report export, expanded About, Help & Support, and Application Updates screens, updated Android/Gradle & backend dependencies, and automated draft release packaging (`LunaCare.apk`, `LunaCare.aab`, `SHA256SUMS.txt`).
- **v1.0.0:** Initial native Android Room database release with period tracking, daily check-ins, medical journal, menstrual cup care, and educational library.

---

## Contributing, Security & Support

- **Contributing:** Fork the repository, create a feature branch, run `./gradlew testDebugUnitTest lint` and relevant Rust/backend tests, and open a Pull Request. Use only synthetic data in tests and screenshots.
- **Security:** Please report vulnerabilities responsibly following [SECURITY.md](SECURITY.md). Do not post exploitable details in public issues.
- **Support:** Open an issue in [GitHub Issues](https://github.com/abrarjawadabir2/luna-care/issues) (without sharing personal medical information).
- **License:** Licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE).
