# Launcher (Windows Desktop): Agent Instructions

Follow all rules in [../AGENTS.md](../AGENTS.md) first.

## Ownership
- `launcher/src/`: React 19 + TypeScript UI, WebAudio adapter (`audio/AudioEngine.ts`), Together room adapter (`together/`), YouTube worker (`yt-worker/`), shared components (`components/`, `components/views/`), ordered stylesheets (`styles.css` importing `styles/*.css`).
- `launcher/src-tauri/`: Tauri v2 adapter, loopback stream/HLS proxy (`audio_proxy.rs`), native WASAPI integration (`native_audio.rs`), device connect (`device_connect.rs`), integrations (`integrations.rs`), secrets (`secrets.rs`).

## Rules
- Do not recreate backend business logic in TypeScript; route shared operations through Tauri commands backed by `crates/sonora-core`.
- Reuse existing UI primitives (`CoverArt`, `TrackRow`, `ShelfCard`, `ShelfSection`, `PageChrome`, `RubberSegment`, `ElasticSlider`, `GlideSelect`, `SignalPathModal`, `SwipeToast`, etc.).
- Keep desktop styling centralized under `launcher/src/styles/` (imported in exact cascade order by `launcher/src/styles.css`) with consistent hover/focus/active/selected/disabled/loading states.
- Guard async playback, radio, lyrics, and stream requests with epoch/staleness checks so late responses never hijack current playback.
- Avoid `content-visibility: auto` clipping traps with overflowing tooltips or popovers inside rows.
- Never trigger native `window.confirm` / `window.alert`; use Sonora frosted confirmation modals.
- Always route external OAuth/browser links through `open_external_url` on Windows.
- Test locally with direct release exe (`cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`) instead of full installers unless requested.
- Required checks after edits: `npm.cmd --prefix launcher run build` (`build:worker && tsc --noEmit && vite build`) and relevant `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib` / `cargo check`.
