# App (Android Client): Agent Instructions

Follow all rules in [../AGENTS.md](../AGENTS.md) first.

## Ownership
- `app/`: Jetpack Compose UI, navigation, theme, Android platform adapters (`MediaSession`, foreground service, notifications, widgets, audio routing, permissions).
- `core/`: Bridge (`core/src/main/java/com/sonora/core/RustCore.kt`), native adapters, and legacy Kotlin backend modules being retired into `crates/sonora-core`.

## Rules
- **NEVER modify `core/src/main/java/com/sonora/playback/dsp/AudioDsp.kt`.**
- Do not add new business logic in Kotlin when it belongs in `crates/sonora-core`; expose it through `RustCore.kt` and `crates/sonora-core/src/ffi.rs`.
- Do not remove a Kotlin fallback until the Rust implementation has verified parity and passing unit tests.
- Host-JVM unit tests run directly against `sonora_core` via `host_jvm_jni` (`sonora.host.jni=true`); keep Robolectric temp-copy loading working on Windows.
- Preserve existing user data, keystore signing, and backup compatibility. Never run connected Gradle device tests (`connectedDebugAndroidTest`, `connectedCheck`) on the user's primary phone.
- When changing Android UI, align tokens and visual language with Sonora's Matt Brushed Metal identity while keeping mobile-native layouts and touch ergonomics.
- Required checks after edits: relevant `.\gradlew.bat :core:testDebugUnitTest --tests "..." :app:compileDebugKotlin --offline --console=plain` (and `scripts/build-android-core.ps1` if Rust FFI changed).
