# Android test releases

## 1.7.0 candidate

The Android application ID stays unchanged. Version code 10700 replaces 1. The build no longer imports root environment files into the app. The public package has a consistent name and a SHA-256 checksum.

1. Review the changes on main and wait for CI. Confirm the existing distribution certificate and a higher version code than any prior installation. Keep the original signing key backed up privately.
2. Configure the three signing secrets listed in the README. Push the matching tag `v1.7.0` on the reviewed commit. CI builds a signed APK and AAB. The AAB stays in the workflow artifact.
3. Check the draft release. Run `sha256sum -c LunaCare.apk.sha256` and `apksigner verify --print-certs LunaCare.apk`. Compare the certificate fingerprint with the trusted previous distribution certificate. A checksum alone cannot establish publisher identity.
4. On test devices, check fresh installation, offline launch, saving a sample entry and reopening it. Install over the previous signed build and verify that the entry remains. Check Android 7 and a current Android version.
5. Publish as a prerelease only after these checks pass. Keep failed candidates in draft. Never ask users to uninstall to work around a signing mismatch. Use a higher version code for fixes.

For future releases increment both Gradle version fields and update the release notes before tagging.
