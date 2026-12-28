# Security Policy

## Reporting a Vulnerability

Please do **not** open public GitHub issues for security vulnerabilities, signing issues, credential exposure, or abuse reports.

Report security issues privately by email: **me@kuberbassi.com**

Include:
- Affected component (Android app, Windows desktop launcher, Rust core, web app, or lossless add-on Worker).
- Sonora version and commit/tag if known.
- Steps to reproduce or proof of concept.
- Potential impact and any suggested mitigation.

## Supported Versions

Security fixes are applied to the latest `main` / `release` build line (`0.5.x`). Older versions should upgrade to the latest signed GitHub Release.

## Signing & Update Integrity

- Windows release checksums (`checksums-sha256.txt`) are signed with Ed25519 (`keys/desktop-update-ed25519.pem`).
- Android release APKs are signed with the project release keystore and verified against `SONORA_KEYSTORE_SHA256`.
- First-party lossless add-on enrollment uses Android hardware keystore attestation verified against `APP_CERT_SHA256`.
