# Crates (Shared Rust Backend): Agent Instructions

Follow all rules in [../AGENTS.md](../AGENTS.md) first.

## Ownership
- `sonora-model`: Shared domain models and pure helpers (`Track`, artist splitting, etc.).
- `sonora-config`: Shared configuration schema and defaults.
- `sonora-db`: SQLite persistence, migrations, `BackupDocument` v2, history/Wrapped storage.
- `sonora-ytm`: YouTube Music, stream resolution, cipher ops, Spotify matching, lyrics, podcasts, audiobooks, comments, Subsonic, discovery filter.
- `sonora-audio-core`, `sonora-dsp`, `sonora-spatial`, `sonora-mix`, `sonora-wasapi`: Audio decode, DSP, spatial processing, automix, Windows WASAPI output.
- `sonora-core`: Authoritative shared runtime, queue/playback state machine, sync/connect/together logic, backup orchestration, and C ABI / host-JVM JNI bridge (`src/ffi.rs`).

## Rules
- Run Cargo with `--offline`. Do not add dependencies or churn `Cargo.lock`.
- Audio callbacks must be allocation-free, lock-free, and I/O-free.
- All HTTP calls require explicit timeouts and bounded retries.
- Never replace live YouTube streams or unverified-duration items with external lossless/JioSaavn mirrors.
- Keep `src/ffi.rs` backward-compatible across Android JNI and host-JVM tests. Never swallow errors into silent success JSON.
- Preserve SQLite backward compatibility and transactional integrity. Never reset user data or drop tables in migrations.
- Android `.so` outputs built via `scripts/build-android-core.ps1` must remain 16 KB page aligned.
- Run targeted `cargo test -p <crate> --offline --lib` for every crate you modify.
