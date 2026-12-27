# Sonora RustCore Migration Matrix (Milestone 2)

**Audited:** 2026-12-26 +0530
**Scope:** All 43 packages / 310 Kotlin files in `core/src/main/java/com/sonora/`, all 10 Rust crates in `crates/`, and all 14 Tauri Rust adapter files in `launcher/src-tauri/src/`.

> Legend:
> - **MIGRATED**: Shared logic runs directly in Rust (`crates/sonora-core` / `crates/sonora-*`); Kotlin delegates directly without duplicate fallback logic.
> - **PARTIAL**: Rust implementation exists and is used by desktop and/or part of Android; remaining Kotlin paths still need delegation or parity verification.
> - **LEGACY**: Still implemented independently in Kotlin; queued for future migration wave.
> - **NATIVE**: Legitimate platform-specific adapter (retained intentionally in Kotlin or Tauri/Win32).

---

## 1. Complete Package Migration Matrix (`core/src/main/java/com/sonora/`)

| Package | Files | Existing Kotlin responsibility | Rust implementation | Android adapter | Desktop adapter | Status |
|---|---:|---|---|---|---|---|
| `core` | 3 | `RustCore.kt` JNI/host-JVM bridge & DTOs | `sonora-core/src/ffi.rs` (115+ actions, Android + host-JVM JNI) | `RustCore.kt` | Tauri `invoke` (`integrations.rs`, `lib.rs`) | MIGRATED |
| `audiobooks` | 1 | `Audiobooks.kt` LibriVox search/book/chapter URL | `sonora-ytm/src/audiobooks.rs`, `sonora-core/src/ffi.rs` | `Audiobooks.kt` (delegates directly, Wave 2) | `integrations.rs` (`search_audiobooks`, `fetch_audiobook`, `audiobook_chapter_url`) | MIGRATED |
| `autoeq` | 1 | `AutoEq.kt` search/profile loading | `sonora-dsp/src/autoeq.rs`, `sonora-core/src/ffi.rs` | `AutoEq.kt` (delegates directly, Wave 2) | `integrations.rs` / DSP settings | MIGRATED |
| `comments` | 1 | `SongComments.kt` thread/page reads | `sonora-ytm/src/comments.rs`, `sonora-core/src/ffi.rs` | `SongComments.kt` (delegates directly, Wave 2) | `integrations.rs` (`open_comment_thread`, `fetch_comment_page`) | MIGRATED |
| `podcasts` | 5 | `PodcastFeeds.kt` RSS search/browse + WorkManager refresh | `sonora-ytm/src/podcasts.rs`, `sonora-core/src/ffi.rs` | `PodcastFeeds.kt` (Wave 2) + WorkManager scheduling | `integrations.rs` (`search_rss_podcasts`, `browse_podcast_show`) | MIGRATED (refresh scheduler NATIVE) |
| `subsonic` | 2 | `Subsonic.kt` OpenSubsonic REST client & cover/stream URLs | `sonora-ytm/src/subsonic.rs`, `sonora-core/src/ffi.rs` | `Subsonic.kt` (delegates directly, Wave 2) | `integrations.rs` + `audio_proxy.rs` (`subsonic:*`) | MIGRATED |
| `links` | 1 | `MusicLinks.kt` external link detection & UniTune parsing | `sonora-ytm/src/links.rs`, `sonora-core/src/ffi.rs` | `MusicLinks.kt` (delegates directly, Wave 3) | `parse_music_link` / shared crate | MIGRATED |
| `connect` | 10 | `ConnectGroup`, `PlayMail`, `ConnectMessages`, `ConnectSession` crypto/guards/messages | `sonora-core/src/connect.rs`, `connect_session.rs` | Wave 1 delegates directly; relay WebSocket transport NATIVE | `launcher/src-tauri/src/device_connect.rs` | PARTIAL (crypto/guards MIGRATED; relay transport remaining) |
| `together` | 7 | `VoiceFrames.kt` codec packing, `RoomSession`, `Nostr`, `Voice` | `sonora-core/src/together.rs` (room codes, voice frames, Schnorr/ECDH, relay crypto) | `VoiceFrames.kt` (Wave 1); mic/audio track NATIVE | `launcher/src/together/` + `sonora-core` | PARTIAL (voice framing/crypto MIGRATED; room session loop remaining) |
| `history` | 14 | `History.kt` account merge, Replay/Wrapped aggregation, DailyMixes, Daylist, GenreMixes | `sonora-core/src/account_history.rs`, `sonora-db/src/lib.rs`, `sonora-ytm/src/reco.rs` | `History.kt` (Wave 1 merge delegated); local UI flows remain | `integrations.rs` + `runtime.rs` | PARTIAL |
| `library` | 13 | `LibraryStore.kt`, `PlaylistSync.kt`, `LikedSync.kt`, `SmartPlaylists.kt` | `sonora-db/src/lib.rs`, `sonora-core/src/runtime.rs` | `LibraryStore.kt` (Wave 1 partial); sync workers remain | `integrations.rs` + `runtime.rs` | PARTIAL |
| `releases` | 2 | `NewReleases.kt`, `ArtistSync.kt` | `sonora-ytm/src/releases.rs`, `sonora-core/src/runtime.rs` | `NewReleases.kt` mirrors to `RustCore`; WorkManager/notifications NATIVE | `integrations.rs` | PARTIAL |
| `addons` | 12 | `AddonModels.kt` manifest validation, `AddonResolver`, `AddonHttp`, `FirstPartyAddonAuth` | `sonora-core/src/addons.rs` (URL/SSRF/manifest/FLAC header validation) | `AddonModels.kt::manifest` delegates directly (Wave 3); resolver/HTTP remain | `sonora-ytm/src/stream.rs` (`try_lossless_addon`) | PARTIAL |
| `telegram` | 14 | `TelegramKeys.kt` validation, `TelegramCache`, `TelegramFormats`, `TelegramSession`, `TelegramStore` | `sonora-core/src/telegram.rs` (keys/IDs/cache filenames/TDLib JSON protocol) | `TelegramKeys.{validId,validHash}` delegates directly (Wave 3); TDLib JNI/cache remain | Planned `tdjson.dll` adapter | PARTIAL |
| `backup` | 2 | `BackupValidation.kt`, `BackupRestore.kt` | `sonora-core/src/backup.rs`, `sonora-db/src/lib.rs` (BackupDocument v2 + SHA-256) | Cross-platform v1/v2 import supported; Kotlin export still writes Android v1 format | `lib.rs` + `SettingsView.tsx` (full v2 export/preview/restore) | PARTIAL |
| `download` | 9 | `SmartDownloads.kt`, `Downloads.kt`, `DownloadRules.kt`, `DownloadExport.kt` | `sonora-core/src/downloads.rs` (smart rules/budget/range logic) | WorkManager/MediaStore I/O NATIVE; orchestration still in Kotlin | `integrations.rs` download queue | PARTIAL |
| `reco` | 14 | `SongTraits.kt`, `Recommendations.kt`, `GenreDiscover.kt` | `sonora-mix/src/traits.rs`, `sonora-ytm/src/reco.rs`, `sonora-core/src/runtime.rs` | `SongTraits.kt` mirrors writes to `RustCore`; local scoring remains | `runtime.rs::recommend_up_next` | PARTIAL |
| `recognize` | 3 | `Recognizer.kt`, `Shazam.kt`, `Signature.kt` | `sonora-core/src/recognize.rs` (fingerprinting core) | AudioRecord mic capture NATIVE; Shazam HTTP remains | Not yet exposed in desktop UI | PARTIAL |
| `mix` | 5 | `MixAnalysis.kt`, `MixAnalyzer.kt`, `BlendContinuity.kt`, `Traits.kt` | `sonora-mix/src/{continuity,features,planner,traits}.rs` | Kotlin analyzer still runs locally | `sonora-core` / `sonora-mix` | PARTIAL |
| `playback` | 49 | `PreloadPlanner`, `PlaybackService`, `Crossfade`, `CastMirror`, `SongSources`, etc. | `sonora-core/src/{player_state,queue,preload}.rs`, `sonora-audio-core/` | `PreloadPlanner` calls `RustCore`; MediaSession/foreground service/AudioFocus NATIVE | `native_audio.rs` + `AudioEngine.ts` + `App.tsx` | PARTIAL (state/queue/preload MIGRATED; service NATIVE) |
| `dsp` | 4 | **`AudioDsp.kt` (PROTECTED, DO NOT MODIFY)**, `OutputEqualizer`, `SoundEffects` | `sonora-dsp/src/*`, `sonora-spatial/src/lib.rs` | Protected legacy DSP; Android audio effects NATIVE | `sonora-dsp` + `AudioEngine.ts` (Remix parity) | PARTIAL (`AudioDsp.kt` protected) |
| `nativeout` | 4 | `UsbDirect.kt`, AAudio/USB DAC output | `sonora-core/src/android_audio.rs` (negotiation plan) | USB permission/AAudio hardware driver NATIVE | `sonora-wasapi` (Windows equivalent) | NATIVE (negotiation MIGRATED) |
| `account` | 4 | `AccountStore.kt`, `Lan.kt`, `SessionPairing.kt` | `sonora-core/src/runtime.rs` (cookie mirror), `sonora-core/src/sync.rs` | KeyStore secret sealing NATIVE; pushes cookie to `RustCore` | `secrets.rs` + `phone_pairing.rs` | PARTIAL |
| `settings` | 1 | `AppSettings.kt` | `sonora-config/src/lib.rs` | SharedPreferences/DataStore persistence still local | `sonora-config` JSON persistence | PARTIAL |
| `config` | 2 | Remote config/flags | Not yet unified in `sonora-config` | Local Kotlin | Build env / config | LEGACY |
| `data` | 33 | `MusicRepository.kt`, `Core.kt`, `Http.kt`, `DebugLog.kt`, misc helpers | `sonora-core/src/runtime.rs`, `sonora-ytm/src/lib.rs` | Calls `RustCore.init` in `Core.kt`; repository still orchestrates Kotlin | `integrations.rs` | LEGACY (high-value future consolidation) |
| `innertube` | 11 | `Innertube.kt`, `InnertubeParser.kt`, `StreamResolver.kt` | `sonora-ytm/src/{lib,stream,ytm_api,cipher}.rs` | Still primary Android YouTube client | `sonora-ytm` (primary desktop client) | LEGACY |
| `potoken` | 5 | `PoTokenGenerator.kt`, `PoTokenWebView.kt` | Desktop JS worker (`launcher/src/yt-worker/`) | Hidden WebView BotGuard NATIVE | `yt_worker.js` | NATIVE (JS runtime required) |
| `lyrics` | 17 | Provider clients, parsers, timing/translation | `sonora-ytm/src/lyrics.rs` (LRC/TTML/QRC + Google Translate/romanize) | Still primary Android lyrics client | `sonora-ytm/src/lyrics.rs` | LEGACY |
| `spotify` | 12 | `SpotifyLibrary`, `SpotifySync`, `PlaylistImport`, `SpotifyPlaylistWrites` | `sonora-ytm/src/{social,spotify_matcher}.rs` | Still primary Android Spotify client | `sonora-ytm` (pagination + strict matcher) | LEGACY |
| `metadata` | 8 | Deezer, Apple Music, MusicBrainz metadata helpers | `sonora-ytm/src/{covers,lib}.rs` | Still local Kotlin | `sonora-ytm` | LEGACY |
| `covers` | 6 | Cover/motion artwork lookup | `sonora-ytm/src/covers.rs` | Still local Kotlin | `sonora-ytm` | LEGACY |
| `local` | 2 | `MusicFolder.kt` local file scanner/tags | `sonora-core/src/player_state.rs` (local scan) | SAF/MediaStore permissions NATIVE | `integrations.rs` (`list_local_library`) | PARTIAL |
| `radio` | 2 | Radio stations list & playback helpers | `sonora-ytm/src/lib.rs` (`fetch_radio_stations`) | Still local Kotlin | `audio_proxy.rs` + `SubViews.tsx` | LEGACY |
| `sponsorblock` | 1 | SponsorBlock segment lookup | Desktop/Rust skip segment API in `integrations.rs` | Still local Kotlin | `integrations.rs` | LEGACY |
| `lastfm` | 1 | Last.fm auth & scrobble | `sonora-ytm/src/social.rs` | Still local Kotlin | `integrations.rs` + `SettingsView.tsx` | LEGACY |
| `listenbrainz` | 1 | ListenBrainz scrobble | `sonora-ytm/src/social.rs` | Still local Kotlin | `integrations.rs` | LEGACY |
| `discord` | 2 | Discord Rich Presence | N/A (platform-native IPC) | Android RPC adapter | `launcher/src-tauri/src/discord_ipc.rs` | NATIVE |
| `cast` | 5 | Google Cast / DLNA | N/A (platform SDK) | Android Cast SDK | Desktop Connect only | NATIVE |
| `remote` | 7 | LAN remote host/client | `sonora-core/src/connect.rs` | Android HTTP/WebSocket host | `device_connect.rs` + `phone_pairing.rs` | NATIVE / PARTIAL |
| `i18n` | 1 | Translation lookup (`Tr.kt`) | N/A (UI strings) | Android resources/i18n | Desktop UI strings | NATIVE |
| `tips` | 1 | One-time UI onboarding tips | N/A (UI state) | Android UI | Desktop `OnboardingView.tsx` | NATIVE |

---

## 2. Rust Backend Completeness (`crates/`)

| Crate | Primary Responsibility | Maturity |
|---|---|---|
| `sonora-model` | Shared domain types (`Track`, `Playlist`, artist splitting) | Stable |
| `sonora-config` | Settings schema, audio/EQ/Remix/endpoints config | Stable |
| `sonora-db` | SQLite persistence, migrations, `BackupDocument` v2, history/Wrapped, Spotify match cache | Stable (tested) |
| `sonora-ytm` | Innertube, live-safe stream resolver + cipher ops, strict remix guard, Spotify pagination/matcher, lyrics/romanize, podcasts, audiobooks, comments, Subsonic, links, discovery filter | Stable (68/68 unit tests) |
| `sonora-audio-core` | Symphonia decode, Rubato FFT resample, PCM pipeline, channel layout | Stable |
| `sonora-dsp` | 10-band EQ, AutoEq, bass, convolution, dynamics, loudness, stereo | Stable |
| `sonora-spatial` | Binaural spatial processing | Stable |
| `sonora-mix` | Audio features, traits, continuity, automix planner | Stable |
| `sonora-wasapi` | Windows WASAPI shared/exclusive output, perceptual volume slew, device/spatial probing | Stable (Windows native) |
| `sonora-core` | Authoritative runtime, queue/playback state, backup, sync, connect/together crypto, downloads, addons, telegram protocol, recognize, C ABI + host-JVM JNI | Active hub (62/62 unit tests) |

## 3. Desktop Native Adapters (`launcher/src-tauri/src/`)

| File | Responsibility | Classification |
|---|---|---|
| `audio_proxy.rs` | Loopback byte-range HTTP proxy + live HLS-to-ADTS-AAC relay | NATIVE adapter |
| `native_audio.rs` | Bridges `sonora-wasapi` + `sonora-audio-core` to Tauri | NATIVE adapter |
| `device_connect.rs` | LAN/relay Connect device host & control transport | NATIVE adapter |
| `phone_pairing.rs` | Local AES-256-GCM QR pairing socket | NATIVE adapter |
| `smtc.rs` | Windows System Media Transport Controls | NATIVE adapter |
| `tray.rs` | Windows system tray & background lifecycle | NATIVE adapter |
| `win32_taskbar.rs` | Taskbar thumbbar buttons & window integration | NATIVE adapter |
| `discord_ipc.rs` | Discord desktop named-pipe IPC | NATIVE adapter |
| `secrets.rs` | Windows DPAPI-backed secret storage in SQLite | NATIVE adapter |
| `webview_opt.rs` | WebView2 runtime flags/memory optimization | NATIVE adapter |
| `integrations.rs` | Tauri command surface delegating to `sonora-core` / `sonora-ytm` | Adapter (monitor size: 2136 lines) |
| `lib.rs` | App startup, state wiring, Backup v2 commands | Adapter (923 lines) |
| `state.rs` | Shared Tauri `AppState` | Adapter |
| `main.rs` | Process entry point | Adapter |

---

## 4. Migration Waves Summary

- **Wave 1 (`04757e9a`, verified):** `VoiceFrames`, `ConnectGroup`, `PlayMail`, `ConnectMessages`, `ConnectSession`, `History` (account merge), `LibraryStore` (unique append/projection) + host-JVM JNI bridge.
- **Wave 2 (`04757e9a`, verified):** `Audiobooks`, `AutoEq`, `SongComments`, `PodcastFeeds`, `Subsonic` (zero Kotlin fallbacks).
- **Wave 3 (current pass):** `MusicLinks` (`linkIn`, `parseUniTune`, `parsePlatforms`), `TelegramKeys` (`validId`, `validHash`), `AddonModels` (`AddonProtocol.manifest`, with exact flag/numeric-quality parity fix in `crates/sonora-core/src/addons.rs`).
- **Next waves (recommended order):**
  1. Wave 4: `NewReleases.diff` + `SongTraits` pure math (`tempoGap`, `keySteps`, `roughness`) + `BackupValidation` desktop-compat helper.
  2. Wave 5: `Downloads` smart-selection/budget rules (`smartDownloadAllowed`, `smartDownloadSelection`) via `evaluate_smart_downloads`.
  3. Wave 6: `Lyrics` + `Spotify` + `Last.fm`/`ListenBrainz` + `Radio` + `SponsorBlock` unified behind `sonora-core`.
  4. Wave 7: `Innertube` / `StreamResolver` Android cutover (after live YouTube playback parity + PoToken WebView bridge verified on device).
  5. Wave 8: Decompose oversized adapters (`integrations.rs`, `runtime.rs`, `App.tsx`, `styles.css`, `AppRoot.kt`, `BottomChrome.kt`, `BrowseScreens.kt`).

---

## Migration Wave History & Detailed Log

# Sonora RustCore Migration Tracker

**Last audited:** 2026-12-26 13:27 +0530
**Scope:** Cross-platform runtime reliability & backup/persistence validation on top of `b98d3ea8` (uncommitted local). Built `target/release/sonora-launcher.exe` (32,681,472 B, `0.5.0`), verified isolated launch/WAL creation/hide-to-tray, fixed 5 real backup/persistence defects (Android-to-Windows v1 import, Android Desktop v2 checksum propagation/guard + playlist metadata, `.bak` swap-and-rollback atomic writes/snapshots, `position: 0` preservation, `save_config` warning instead of silent swallow). Physical Android device tests and interactive desktop audio soak tests remain OPEN.
**Companion documents:**
- Governance rules: [AGENTS.md](../AGENTS.md)
- Long-term plan: [SONORA_COMPLETION_ROADMAP.md](../SONORA_COMPLETION_ROADMAP.md)
- Live changelog & verification log: [SONORA_IMPLEMENTATION_TRACKER.md](../SONORA_IMPLEMENTATION_TRACKER.md)
- Earlier package-level inventory: [RUSTCORE_MIGRATION_MATRIX.md](RUSTCORE_MIGRATION_MATRIX.md)

---

## Classification Legend

- **RUST**: Already implemented authoritatively in Rust (`crates/`).
- **PARTIAL**: Rust implementation exists; desktop or Android still duplicates logic, holds competing state, or has unwired FFI actions.
- **KOTLIN**: Still implemented primarily in Kotlin (`core/` or `shared/`).
- **TYPESCRIPT**: Still implemented primarily in TypeScript (`launcher/src/`).
- **NATIVE**: Legitimate platform-specific adapter (kept intentionally on Android or Windows).
- **DUPLICATE / OBSOLETE**: Duplicated logic or legacy compatibility code targeted for consolidation/removal once replacement is verified.

---

## 1. Repository Footprint & Test Baseline

| Area | Files | Lines (approx.) | Tests Present | Notes |
|---|---:|---:|---|---|
| `crates/` (10 Rust crates) | 64 `.rs` | 42,356 | 174 `#[test]` attributes (185 passed, 0 failed, 2 ignored in latest `--workspace --lib` run) | Shared backend core |
| `launcher/src-tauri/src/` | 16 `.rs` | 9,051 | 13 `#[test]` attributes (incl. `audio_proxy`, `autostart`, `updater`) | 161 `#[tauri::command]` registered in `lib.rs` |
| `launcher/src/` | 46 `.ts/.tsx` | >18,000 | **0 test files** (no `test` script in `launcher/package.json`) | `App.tsx` alone is 8,290 lines |
| `core/src/main/java/` | 310 `.kt` | large | 264 test files in `core/src/test/` | Only 21 source files reference `RustCore` |
| `app/src/main/java/` | 230 `.kt` | large | 232 test files in `app/src/test/`, 1 in `app/src/androidTest/` | 0 direct `RustCore` refs (routes via `core/`) |
| `shared/src/jvmMain/` | 7 `.kt` | 1,348 | 3 test files in `shared/src/jvmTest/` | `AlbumMatch`, `Lyrics`, `SongParts`, `ArtistCredits`, `Models`, `RoomCode`, `Schnorr` |
| `web/` | monorepo (`app`, `desktop`, `extension`, `shared`) | separate | separate | Not part of Android/Windows RustCore FFI yet |

---

## 2. Rust Crates Inventory (`crates/`)

| Crate | Files | Lines | Responsibility | Classification |
|---|---:|---:|---|---|
| `sonora-core` | 17 | 12,869 | Authoritative runtime (`runtime.rs`), queue (`queue.rs`), playback state (`player_state.rs`), preload (`preload.rs`), backup v2 (`backup.rs`), sync (`sync.rs`), connect/session (`connect.rs`, `connect_session.rs`), together (`together.rs`), account history (`account_history.rs`), downloads (`downloads.rs`), addons (`addons.rs`), telegram (`telegram.rs`), recognize (`recognize.rs`), android audio negotiation (`android_audio.rs`), C ABI + host-JVM/Android JNI (`ffi.rs`) | RUST (active hub) |
| `sonora-ytm` | 17 | 16,939 | YouTube Music Innertube, stream resolver + cipher ops, strict anti-remix matcher, Spotify unlimited pagination & matcher, lyrics/romanization/Google Translate, podcasts, audiobooks, comments, Subsonic, links, releases, radio, discovery filter, social (Last.fm/ListenBrainz) | RUST (desktop primary; Android still on Kotlin for several providers) |
| `sonora-db` | 1 | 2,938 | SQLite persistence (WAL, `synchronous=NORMAL`, `PRAGMA integrity_check`), 16 tables + `ensure_columns` additive migrations, `BackupDocument` v2, history/Wrapped, playlists/folders, Spotify match cache | RUST (needs modular split later; desktop authoritative, Android still holds 27 `SharedPreferences` files) |
| `sonora-mix` | 5 | 2,948 | Audio features, traits, continuity, automix planner | RUST (Android still runs `MixAnalysis.kt` locally) |
| `sonora-wasapi` | 5 | 2,299 | Windows WASAPI shared/exclusive output, device/spatial probing, perceptual volume slew | NATIVE (Windows) |
| `sonora-dsp` | 9 | 1,546 | 10-band EQ, AutoEq, bass, convolution, dynamics, loudness, stereo | RUST (desktop primary; Android `AudioDsp.kt` protected) |
| `sonora-audio-core` | 7 | 1,470 | Symphonia decoding, Rubato FFT resampling, PCM pipeline | RUST |
| `sonora-model` | 1 | 644 | Shared domain types (`Track`, `Playlist`, artist splitting) | RUST |
| `sonora-config` | 1 | 389 | Settings schema, audio/EQ/Remix/endpoints config, `auto_update`, `launch_at_login` | RUST (desktop authoritative; Android `AppSettings.kt` still local) |
| `sonora-spatial` | 1 | 314 | Binaural spatial processing | RUST |

---

## 3. Android JNI / RustCore Bridge Audit

- **C ABI exports (`crates/sonora-core/src/ffi.rs`):** `sonora_core_version`, `sonora_core_init`, `sonora_core_free`, `sonora_core_snapshot_json`, `sonora_core_dispatch_json`, `sonora_core_string_free`.
- **JNI exports (`RustCore.kt`, 1,213 lines, 82 functions):** `nativeIsLoaded`, `nativeVersion`, `nativeInit`, `nativeFree`, `nativeSnapshotJson`, `nativeDispatchJson` (routed via `dispatchRaw`).
- **Action parity gap:** `crates/sonora-core/src/ffi.rs` has **126** dispatch arms (including a few nested match arms); string matching finds **64** wired in `RustCore.kt` and **60+** not yet directly invoked from `RustCore.kt`:
  - **Queue & Playback (not wired in Kotlin):** `play_tracks`, `next_track`, `previous_track`, `end_of_track`, `jump_to_index`, `enqueue_next`, `enqueue_last`, `move_queue_item`, `remove_queue_item`, `clear_upcoming`, `cycle_repeat`, `toggle_shuffle`, `set_playback_status`, `set_sleep_timer`, `snapshot`.
  - **Library & Playlists (not wired in Kotlin):** `list_playlists`, `set_liked`, `add_tracks_to_playlist`, `remove_tracks_from_playlist`, `reorder_playlist_tracks`, `reorder_playlists`, `update_playlist_details`, `duplicate_playlist`, `set_playlist_pinned`, `create_playlist_folder`, `delete_playlist_folder`, `rename_playlist_folder`, `reorder_playlist_folders`, `move_playlist_to_folder`.
  - **Providers & Discovery (not wired in Kotlin):** `search_all`, `browse`, `fetch_home_recommendations`, `resolve_stream`, `fetch_lyrics`, `check_followed_releases`, `list_followed_artists`, `replay_stats`, `set_ytm_cookie`.
  - **Local / Config / Downloads / Misc (not wired in Kotlin):** `add_local_folder`, `remove_local_folder`, `list_local_library`, `scan_local_folders`, `get_config`, `save_config`, `evaluate_download_playback`, `evaluate_smart_downloads`, `android_negotiate_output`, `recognize_fingerprint`, `addon_parse_flac_info`, `get_song_traits`.
  - **Session/alias variants (check before removing):** `connect_group_*` / `connect_play_mail_*` / `subsonic_connect` / `subsonic_disconnect` / `sync_subsonic_config` (Android uses `session`-scoped or `dispatchRaw` wrappers for some).
- **Files in `core/` referencing `RustCore` (21 total):** `Core.kt`, `AccountStore.kt`, `AddonModels.kt`, `Audiobooks.kt`, `AutoEq.kt`, `SongComments.kt`, `ConnectGroup.kt`, `ConnectMessages.kt`, `ConnectSession.kt`, `PlayMail.kt`, `SmartDownloads.kt`, `History.kt`, `LibraryStore.kt`, `MusicLinks.kt`, `PodcastFeeds.kt`, `SongTraits.kt`, `NewReleases.kt`, `Subsonic.kt`, `TelegramKeys.kt`, `VoiceFrames.kt`, `PreloadPlanner.kt`.
- **Remaining Android fallback guards (`check(RustCore.available)`):** Waves 1-4 removed silent Kotlin fallback logic in `Audiobooks`, `AutoEq`, `SongComments`, `PodcastFeeds`, `Subsonic`, `MusicLinks`, `TelegramKeys`, `AddonModels`, `SmartDownloads`, `SongTraits`, `NewReleases`, `VoiceFrames`, `ConnectGroup`, `PlayMail`, `ConnectMessages`, `ConnectSession`, `History` (merge), and `LibraryStore` (unique append/projection). Full legacy subsystems remain in Kotlin (see Section 5).

---

## 4. Windows Tauri Adapters & Desktop TypeScript Audit

### Tauri Rust layer (`launcher/src-tauri/src/`, 161 registered commands)

| File | Lines | Role | Classification |
|---|---:|---|---|
| `integrations.rs` | 2,115 | Command bridge to `sonora-core` / `sonora-ytm` (also hosts some orchestration that should stay thin) | NATIVE adapter (oversized; monitor) |
| `audio_proxy.rs` | 1,345 | Loopback byte-range HTTP proxy + live HLS-to-ADTS-AAC relay | NATIVE |
| `lib.rs` | 986 | Startup, state wiring, 161-command handler, Backup v2 commands | NATIVE adapter |
| `native_audio.rs` | 766 | Bridges `sonora-wasapi` + `sonora-audio-core` | NATIVE |
| `updater.rs` | 687 | Background silent NSIS updater (SHA-256 verified) | NATIVE |
| `device_connect.rs` | 549 | LAN/relay Connect host & transport | NATIVE / PARTIAL (shares logic with `sonora-core::connect`) |
| `phone_pairing.rs` | 346 | Local AES-256-GCM QR pairing socket | NATIVE |
| `tray.rs` | 331 | System tray & background lifecycle | NATIVE |
| `win32_taskbar.rs` | 313 | Taskbar thumbbars & window integration | NATIVE |
| `secrets.rs` | 245 | Windows DPAPI-backed secret storage in SQLite | NATIVE |
| `discord_ipc.rs` | 165 | Discord desktop named-pipe IPC | NATIVE |
| `smtc.rs` | 154 | Windows SMTC media controls | NATIVE |
| `state.rs` | 87 | Shared Tauri `AppState` | NATIVE |
| `autostart.rs` | 84 | HKCU Run registration (`--autostart`) | NATIVE |
| `webview_opt.rs` | 73 | WebView2 flags & memory tuning | NATIVE |
| `main.rs` | 5 | Entry point | NATIVE |

### Desktop TypeScript backend leakage (`launcher/src/`)

| File / Module | Lines | Backend Logic Still in TypeScript | Classification |
|---|---:|---|---|
| `launcher/src/App.tsx` | 8,290 | 185 `api.*` calls; orchestrates playback transitions, queue mutations, radio epoch guards, repeat/shuffle UI state, and `localStorage` persistence | TYPESCRIPT / DUPLICATE (competing state) |
| `launcher/src/audio/AudioEngine.ts` | 894 | WebAudio graph, `EQ_PRESETS` table (duplicated with `sonora-dsp`), Remix DSP wiring, artwork accent extraction | PARTIAL / DUPLICATE (`EQ_PRESETS`, DSP tuning) |
| `launcher/src/audio/historyThreshold.ts` | 8 | Hardcoded play-count threshold (`min(30_000, duration/2)`) | DUPLICATE (belongs in `sonora-core`) |
| `launcher/src/together/crypto.ts` | 176 | Duplicates `ALPHABET`, `CODE_LENGTH`, `PBKDF2`, `SHA-256`, `AES-GCM` in WebCrypto alongside `invoke('room_...')` | DUPLICATE (already in `sonora-core::together`) |
| `launcher/src/together/nostr.ts` | 143 | Relay WebSocket pooling + event wrappers | PARTIAL (transport NATIVE; protocol belongs in Rust) |
| `launcher/src/together/session.ts` | 764 | Room session state machine & protocol logic in TS | TYPESCRIPT / DUPLICATE |
| `launcher/src/together/voice.ts` | 153 | Voice framing/WebAudio capture | PARTIAL (framing belongs in `sonora-core::together`) |
| `launcher/src/together/inviteQr.ts` | 87 | Invite URL/QR payload parsing | DUPLICATE (move parser to Rust) |
| `launcher/src/yt-worker/main.ts` | 216 | BotGuard / PO token JS worker (`bgutils-js`) | NATIVE (JS runtime required) |
| `localStorage` across 5 files | 30 refs | `App.tsx`, `BeautifulLyrics.tsx`, `ContextMenu.tsx`, `FullscreenPlayer.tsx`, `SubViews.tsx` | PARTIAL (UI prefs OK; domain state should live in Rust DB) |

---

## 5. Subsystem Classification Matrix

| Subsystem | Current Primary Owner | Rust | Android | Windows | Status |
|---|---|---|---|---|---|
| Audiobooks, AutoEq, Comments, Podcasts (feed), Subsonic, MusicLinks, TelegramKeys, Addon manifest | Rust (`sonora-core` / `sonora-ytm` / `sonora-dsp`) | Complete | Direct JNI (Waves 2-3) | Tauri commands | RUST |
| Connect crypto/guards, Together voice frames | Rust (`sonora-core`) | Complete | Direct JNI (Wave 1) | `together/` TS still duplicates parts | PARTIAL |
| Playback & Queue state machine | Split (Rust + `PlaybackService.kt` + `App.tsx`) | `player_state.rs`, `queue.rs`, `preload.rs` | `PlaybackService.kt` (4,296 lines) owns runtime; 15 queue FFI actions unwired | `App.tsx` holds competing UI state | PARTIAL |
| History, Wrapped, Library, Playlists, Folders | Split (`sonora-db` + `LibraryStore.kt` + `History.kt`) | Complete in `sonora-db` + `account_history.rs` | Partial (`LibraryStore` 806 lines; 14 playlist FFI actions unwired) | `integrations.rs` + `sonora-db` | PARTIAL |
| Downloads & Smart Downloads | Split | `downloads.rs` complete | `SmartDownloads.kt` delegated (Wave 4); `Downloads.kt` (999 lines) still Kotlin | `integrations.rs` | PARTIAL |
| Mix Analysis & Traits | Split | `sonora-mix` complete | `SongTraits` math delegated (Wave 4); `MixAnalysis.kt` (1,414 lines) still Kotlin | `sonora-core` | PARTIAL |
| Backup & Restore | Rust v2 (desktop) / Kotlin v1 export (Android) | `backup.rs` + `sonora-db` v2 | Import v1/v2 works; export still v1 | Full v2 UI + atomic restore | PARTIAL |
| Settings & Config | Split | `sonora-config` | `AppSettings.kt` (1,581 lines) in `SharedPreferences` | `sonora-config` JSON | PARTIAL |
| DSP / EQ / Remix | Split | `sonora-dsp` + `sonora-spatial` | `AudioDsp.kt` (**PROTECTED**, do not modify) | `sonora-dsp` + `AudioEngine.ts` duplicate `EQ_PRESETS` | PARTIAL |
| InnerTube / StreamResolver | Desktop: Rust; Android: Kotlin | `sonora-ytm/{lib,stream,cipher,ytm_api}.rs` | `StreamResolver.kt` (2,573), `InnertubeParser.kt` (1,902), `Innertube.kt` (1,662) | Primary desktop client | KOTLIN (Android) |
| Lyrics & Translation / Romanization | Desktop: Rust; Android: Kotlin | `sonora-ytm/src/lyrics.rs` | 17 files (`LyricsRepository.kt` 574, `LyricsQuality.kt` 450) | Primary desktop client | KOTLIN (Android) |
| Spotify Library / Sync / Matcher | Desktop: Rust; Android: Kotlin | `sonora-ytm/{social,spotify_matcher}.rs` | 12 files (`SpotifyWebPlayer.kt` 513) | Primary desktop client | KOTLIN (Android) |
| Metadata / Covers / Lossless Matcher | Desktop: Rust; Android: Kotlin | `sonora-ytm/{covers,lib}.rs` + `sonora-core/addons.rs` | `metadata/` (8), `covers/` (6), `lossless/` (12; `TrackMatcher.kt` 945) | Primary desktop client | KOTLIN (Android) |
| Radio / SponsorBlock / Last.fm / ListenBrainz | Desktop: Rust; Android: Kotlin | `sonora-ytm/{lib,social}.rs` + `integrations.rs` | `radio/` (2), `sponsorblock/` (1), `lastfm/` (1), `listenbrainz/` (1) | Primary desktop client | KOTLIN (Android) |
| `MusicRepository.kt` & `core/data/config/` | Kotlin | Covered across `runtime.rs` / `sonora-ytm` | `MusicRepository.kt` (1,152 lines) | `integrations.rs` | KOTLIN |
| `shared/` KMP module | Duplicated shared logic | Mostly covered in `sonora-model`, `sonora-ytm`, `sonora-core::together` | Still imported by `core/` & `app/` | Not used | DUPLICATE |
| Platform-native adapters | Native | N/A | MediaSession, foreground service, AudioFocus, Cast, Discord, PoToken WebView, SAF/MediaStore, USB/AAudio, KeyStore, i18n, tips | WASAPI, SMTC, Tray, Taskbar, DPAPI, Discord IPC, WebView2, Autostart, Updater, HLS proxy, `yt-worker` | NATIVE |

---

## 6. Database Ownership, Persistence & State Sync Audit

- **Desktop authoritative DB:** `sonora-db` (SQLite, WAL mode, `synchronous = NORMAL`, `PRAGMA integrity_check`, atomic Backup v2 restore + pre-restore safety copy). 16 tables: `songs`, `liked`, `android_library_likes`, `plays`, `playlists`, `playlist_songs`, `playlist_folders`, `settings`, `spotify_sync_links`, `spotify_track_cache`, `downloads`, `local_folders`, `local_tracks`, `followed_artists`, `subsonic_servers`, `sync_state`. Additive column migrations via `ensure_columns` (no destructive schema resets).
- **Android persistence split:** `core/` does NOT use Room or `SQLiteOpenHelper`; it stores domain state across **27 `SharedPreferences` files** (`account`, `artist_genres`, `artist_photos`, `artist_sync`, `audio_addons`, `audiobooks`, `connect`, `discord`, `home_dismissals`, `home_engagement`, `home_mixes`, `innertubex_player_config`, `lastfm`, `library_projection`, `listenbrainz`, `playlist_listens`, `preload-origins`, `recognized`, `remote_config`, `settings`, `spotiflac`, `subsonic`, `taste_model`, `tips`, `together`, `updates`, `upgraded_tracks`).
- **Compelling risks identified:**
  1. `RoomSession.kt` (45 prefs calls) and `Together.kt` (26 prefs calls) hold independent persistence from Rust.
  2. `AppSettings.kt` (1,581 lines) and `sonora-config` have separate schemas.
  3. Android Backup export still emits v1 format while desktop exports v2 (`BackupDocument`).
  4. `launcher/src/App.tsx` holds `localStorage` state (30 refs across 5 files) that must stay clearly scoped to ephemeral UI state rather than library/playback truth.

---

## 7. Test Coverage & Gaps

- **Strong coverage:** `sonora-ytm` (68 tests), `sonora-core` (62 tests), `core/src/test` (264 files), `app/src/test` (232 files).
- **Critical missing coverage:**
  1. **Zero automated tests in `launcher/src/`** (no Vitest/Jest runner or unit tests for `App.tsx` state transitions, `historyThreshold.ts`, `together/crypto.ts`, or `api.ts`).
  2. **No cross-platform contract test suite** verifying identical JSON request/response envelopes and error codes between Tauri (`launcher/src-tauri`) and JNI (`RustCore.kt`).
  3. **No automated Android Backup v2 export + desktop restore round-trip test** verifying zero data loss across `SharedPreferences` -> `sonora-db`.
  4. **Thin `app/src/androidTest/`** (1 file) and no automated live two-device Connect/Together harness.
  5. **No `Cargo`/ESLint/Detekt boundary gates** enforcing `AGENTS.md` rules in CI.

---

## 8. Dependency Graph

```mermaid
flowchart TD
  subgraph Frontends["Platform Frontends & Native Adapters"]
    WinUI["Windows React UI (launcher/src)"]
    Tauri["Tauri Adapter (launcher/src-tauri: 161 cmds)"]
    AndUI["Android Compose UI (app/: 230 kt)"]
    AndCore["Android Legacy Core (core/: 310 kt)"]
    SharedKMP["shared/ KMP (7 kt - duplicate target)"]
  end

  subgraph Bridge["RustCore Boundary"]
    FFI["sonora-core::ffi (C ABI + JNI: 126 arms)"]
  end

  subgraph Rust["Authoritative Rust Backend (crates/)"]
    Core["sonora-core (runtime, queue, sync, backup, together, connect)"]
    DB["sonora-db (SQLite WAL, Backup v2)"]
    YTM["sonora-ytm (Innertube, stream, lyrics, spotify, social)"]
    DSP["sonora-dsp + sonora-spatial + sonora-audio-core"]
    Mix["sonora-mix"]
    Model["sonora-model + sonora-config"]
    WASAPI["sonora-wasapi (Windows native)"]
  end

  WinUI --> Tauri
  Tauri --> Core
  Tauri --> YTM
  Tauri --> WASAPI
  AndUI --> AndCore
  AndCore --> SharedKMP
  AndCore --> FFI
  FFI --> Core
  Core --> DB
  Core --> YTM
  Core --> DSP
  Core --> Mix
  Core --> Model
  YTM --> Model
  DB --> Model
  DSP --> Model
  Mix --> Model
```

---

## 9. Recommended Migration Order (Phase 2 Onward)

1. **Phase 2 (Shared Contracts & Error Envelope) - DONE:** Define canonical versioned command/response/error DTOs and async cancellation/epoch conventions shared by `sonora-core::ffi` (JNI) and `launcher/src-tauri` (Tauri), plus add a lightweight contract test suite.
2. **Phase 3A (Low-Risk Pure Logic & Duplication Cleanup) - DONE (scoped safely):**
   - Fixed real `together.rs` room-code mismatch (`6` chars generic alphanumeric -> `12` chars `23456789ABCDEFGHJKLMNPQRSTUVWXYZ` matching Android `RoomCode.kt` & desktop `crypto.ts`) + added `parse_room_code`.
   - Established canonical `GRAPHIC_EQ_PRESETS` (`sonora-dsp`), `should_report_youtube_play` (`sonora-core::account_history`), and `album_{bare_title,same_title,from_title,shares_artist}` (`sonora-model`).
   - Wired FFI (`together_parse_code`, `eq_presets`, `should_report_youtube_play`, `album_*`), Tauri `get_eq_presets`, `RustCore.kt` wrappers, and `MusicRepository.kt` `AlbumMatch` delegation.
   - Left `:shared` KMP files intact (pure JVM module with no `:core` dependency, imported by legacy desktop Kotlin too) and kept `inviteQr.ts` as UI QR matrix rendering.
   - Added Node drift-prevention tests for `crypto.ts`, `AudioEngine.ts` `EQ_PRESETS`, and `historyThreshold.ts`.
3. **Phase 3B (Provider Unification on Android - Wave 5):** Unify `lastfm`, `listenbrainz`, `sponsorblock`, `radio`, and `lyrics` behind `sonora-core` + `sonora-ytm`, wiring `RustCore.kt` and deleting verified Kotlin duplicates.
4. **Phase 3C (Library, Backup v2, Settings & Spotify Parity - Wave 6):** Wire Android playlist/folder/liked/history FFI actions, upgrade Android Backup export to `BackupDocument` v2, unify `spotify` + `lossless/TrackMatcher` + `covers`/`metadata`, and align `AppSettings.kt` schema with `sonora-config`.
5. **Phase 3D (Playback Queue & State Unification - Wave 7):** Wire the 15 unwired queue/playback FFI actions into `PlaybackService.kt`, reconcile `App.tsx` local state against `PlayerSessionState` + `PlaybackQueueEngine`, and unify `MixAnalysis.kt` / `Downloads.kt` orchestration.
6. **Phase 3E (InnerTube / StreamResolver Cutover - Wave 8):** Cut Android playback resolution over to `sonora-ytm::stream` after verifying PoToken WebView bridge and live HLS/fMP4 behavior on device.
7. **Phase 4 (Oversized-File Decomposition & Test Harness):** Decompose `App.tsx`, `integrations.rs`, `sonora-db/src/lib.rs`, `PlaybackService.kt`, and `MusicRepository.kt`, and introduce Vitest tests in `launcher/src/`.

---

## 17. Cross-Platform Runtime Reliability & Backup Integrity Validation (2026-12-26 13:27 +0530)

- **Backup & persistence defects fixed (zero schema change):**
  1. `crates/sonora-core/src/backup.rs`: Added `parse_android_v1_backup` so Windows restores native Android v1 backups (`{"app":"Sonora","version":1,...}`), preserving liked tracks, playlists (`coverUrl`, `spotifyRevision`, `createdAt`), and play history/Wrapped metadata while rejecting malformed/truncated/wrong-version inputs.
  2. `core/src/main/java/com/sonora/data/backup/BackupValidation.kt`: Propagated RustCore `checksum_verified` into `BackupPreviewSummary`, blocked silently accepting checksummed Desktop v2 backups when `!RustCore.available`, and preserved `createdAt`, `spotifyRevision`, and `coverUrl`.
  3. `crates/sonora-core/src/backup.rs::write_file_atomic` and `crates/sonora-db/src/lib.rs::create_snapshot`: Replaced pre-rename `remove_file(dest)` with `.bak` stage + rename + rollback on failure.
  4. `crates/sonora-core/src/runtime.rs::restore_backup_json`: Preserved explicit playlist `position: 0` when any playlist has non-zero position, and reported `save_config` errors as warnings with `settings_applied = 0` instead of swallowing them.
- **Known cross-platform persistence gap (documented, untouched):** Android `History.kt` caps JSON history at `MAX_RECORDS = 10_000` (desktop SQLite allows up to `500_000` in backups). `playback_queue_v1` is intentionally device-local and excluded from cross-platform `BackupDocument` v2.
- **Oversized-file baseline (Phase 5, deferred until runtime stability):** `launcher/src/App.tsx` (8,147 lines), `core/src/main/java/com/sonora/playback/PlaybackService.kt` (4,056 lines), `crates/sonora-core/src/runtime.rs` (2,968 lines), `crates/sonora-db/src/lib.rs` (2,614 lines), `launcher/src-tauri/src/integrations.rs` (1,740 lines), `core/src/main/java/com/sonora/data/MusicRepository.kt` (1,081 lines).
- **Release version alignment:** `launcher/package.json`, `launcher/src-tauri/Cargo.toml`, `launcher/src-tauri/tauri.conf.json`, and `app/build.gradle.kts` (`versionCode = 2`) are all aligned at `0.5.0`.
- **Verification (2026-12-26 13:27 +0530):**
  - Automated unit/integration: `sonora-core` **72/72**, `sonora-db` **12/12**, `sonora-launcher` **15/15 (+1 ignored)**, `BackupValidationTest` **4/4**, `BackupRestoreTest` **2/2**.
  - Desktop release exe build: `target/release/sonora-launcher.exe` (32,681,472 B, `ProductVersion 0.5.0`).
  - Desktop isolated smoke test: launched PID `6220` (`44.8 MB` WS, window `"Sonora"`, SQLite WAL files created, `WM_CLOSE` hid to tray; PID `22780` untouched).
  - Emulator: not rerun this turn (previous `dc3b17c3` run passed install/load/restart on `Medium_Phone_API_37.0` / Android 17 `x86_64`).
  - Physical Android hardware: **not executed** (`adb devices -l` empty).
  - Manual interactive desktop audio/HLS/Repeat-One/sleep-timer/network-drop tests: **not executed**.
  - Android `.so` rebuild pending for `backup.rs`/`sonora-db` changes (`scripts/build-android-core.ps1`) before next APK.

---

## 16. Complete Desktop Playback State Unification (2026-12-26 13:07 +0530)

- **RustCore authoritative queue/session upgrades (`crates/sonora-core/src/{queue.rs,runtime.rs,lib.rs}`):**
  - Added `#[serde(default)] pub revision: u64` on `QueueSnapshot` (monotonically incremented on every queue mutation, even within the same track `epoch`) so out-of-order async IPC replies cannot roll back rapid mutations.
  - Added `PersistedQueueState` (`export_persisted`, `restore_persisted`) persisted in SQLite `settings` under `playback_queue_v1` (zero schema change) and restored on `SonoraCore::open` as `PlaybackStatus::Paused` (never auto-blasts audio on startup).
  - Added `replace_with_list_options` (`preserve_shuffle` keeps the clicked song anchored while shuffling the rest; `start_shuffled` picks a seeded anchor and preserves original order for unshuffle), `replace_upcoming`, `patch_tracks`, `set_repeat`, `set_shuffle_mode`, `append_autoplay`, `patch_queue_tracks`, `player_state`.
  - Fixed `previous_track` `RestartCurrent` branch to preserve `Playing`/`Paused` status and reset `position_ms = 0` without forcing `Buffering`.
  - Wired `record_listen_outcome` to steer `self.queue` internally via `steer_upcoming_autoplay`.
- **Desktop Tauri bridge & TS projection (`launcher/src-tauri/src/lib.rs`, `launcher/src/state/playbackSync.ts`, `launcher/src/api.ts`):**
  - Expanded `core_*` Tauri commands from 8 to **19** (`core_playback_snapshot`, `core_play_tracks`, `core_enqueue_next`, `core_enqueue_last`, `core_append_autoplay`, `core_replace_upcoming`, `core_patch_queue_tracks`, `core_next_track`, `core_previous_track`, `core_jump_to_index`, `core_cycle_repeat`, `core_set_repeat`, `core_toggle_shuffle`, `core_set_shuffle_mode`, `core_remove_queue_item`, `core_move_queue_item`, `core_set_playback_status`, `core_set_sleep_timer`, `core_clear_upcoming`), returning atomic `{ ..., queue, player }`.
  - Added typed DTOs and deterministic helpers in `playbackSync.ts`: `projectQueueSnapshot`, `isSnapshotFresh`, `reconcileQueueSnapshot`, `fromRustRepeatMode`, `toRustRepeatMode`, `sleepTimerEndsAtMs`, `peekNextQueueIndex`.
- **`launcher/src/App.tsx` refactored to single-owner projection:**
  - Removed `sessionBackStackRef`, `unshuffledUpcomingRef`, `playNextItemsRef`, `fisherYates`, `identifyQueueTracks`, `computeNextQueueTarget`, `replaceQueue`, and all local `playbackEpochRef.current += 1` increments.
  - Added `applyCoreQueueSnapshot` / `applyCorePlayerState` / `applyCoreResult` as the sole writers of `setQueue`, `setQueueIndex`, `setRepeatMode`, `setShuffled`, and projected `autoplayIdsRef`.
  - Switched `activeVideoKey` from `queueIndex` to `localSong.queue_item_id ?? 0` so queue shifts around the active track never trigger unintended restarts.
  - Added `streamGuardRef` strictly for aborting in-flight stream/radio I/O callbacks without drifting `playbackEpochRef` ahead of Rust's `epoch`.
  - Added `restoredAwaitingPlayRef` so persisted queues hydrate paused on startup and resume cleanly at the restored position on Play.
  - Delegated `playFromList`, `playShuffled`, `selectQueueIndex`, `insertPlayNext`, `appendToQueue`, `removeQueueItem`, `moveQueueItem`, `clearUpcoming`, `startRadioFor`, `stepQueue` (incl. `Repeat One` and 3s Previous rule), gapless handoff, `recordListenOutcome` refresh, `applyResolvedDurations`, `replaceUpcoming`, Connect remote `repeat`, `togglePlay`/`seekSecSynced`/`roomPlay`/`roomSeek`, and sleep timer to `api.core*`.
- **Verification (2026-12-26 13:07 +0530):**
  - `cargo test -p sonora-core --offline --lib`: **70 passed, 0 failed, 0 ignored** (incl. `preserve_shuffle_keeps_selected_track_and_shuffles_rest`, `start_shuffled_revision_replace_upcoming_patch_and_persist_round_trip`, `persisted_queue_survives_reopen_paused_and_previous_restart_preserves_status`, updated `core_initializes_persists_config_likes_queue_and_sleep_timer`).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: **15 passed, 0 failed, 1 ignored** (incl. expanded `core_playback_queue_contract_matrix`).
  - `cargo build --manifest-path launcher/src-tauri/Cargo.toml --offline`: **passed** (`dev` profile in `51.61s`).
  - `npm.cmd --prefix launcher test`: **11 passed, 0 failed** (incl. 19-command `core_*` parity, deterministic projection/staleness tests, and static `App.tsx` zero-competing-state invariant).
  - `npm.cmd --prefix launcher run build`: **passed** (`build:worker && tsc --noEmit && vite build`, `dist/assets/index-hXdFqwu5.js`).
  - **Not executed:** Live desktop audio playback / UI click-through soak test against the rebuilt desktop binary and live YouTube streams; Android `.so` rebuild not rerun (no `ffi.rs` changes; `QueueSnapshot.revision` is `#[serde(default)]` additive).
- **Remaining work:** Live desktop audio/UI soak test (including persisted queue resume, shuffle/unshuffle, Repeat One loop, and live HLS stations), physical Android hardware verification, and optional future decomposition of oversized `App.tsx` UI views.

---

## 15. Final Pending Items, Android `.so` Rebuild & Emulator Verification (2026-12-26 12:53 +0530)

- **Android `LastFmTest.kt` added:** Created `core/src/test/java/com/sonora/data/lastfm/LastFmTest.kt` (3 Robolectric tests covering wiki summary parsing/stripping, untrusted/short payload rejection, and scrobble enqueue/clear lifecycle). XML result: **3 passed, 0 failed, 0 skipped**.
- **Desktop `App.tsx` wired to `api.core*` + `reconcilePlayerSession`:**
  - Imported `reconcilePlayerSession` and `AuthoritativePlayerSessionState` from `./state/playbackSync`.
  - Added startup `useEffect` calling `api.corePlaybackSnapshot()` and reconciling through `reconcilePlayerSession`.
  - Mirrored `toggleShuffle` -> `api.coreToggleShuffle(Date.now())`, `cycleRepeat` -> `api.coreCycleRepeat()`, and `playFromList` -> `api.corePlayTracks(...)` + `api.coreSetPlaybackStatus("Playing", 0)` (non-blocking `.catch(() => {})`).
  - Note: `App.tsx` still retains local React refs/state (`queue`, `queueIndex`, `sessionBackStackRef`, `unshuffledUpcomingRef`, `playNextItemsRef`) and does not yet mirror `clearUpcoming` to `api.coreClearUpcoming`.
- **Android 3-ABI native rebuild (`scripts/build-android-core.ps1`, picks up `contract.rs` `missing field` fix):**
  - `core/src/main/jniLibs/arm64-v8a/libsonora_core.so`: **15,794,800 bytes**
  - `core/src/main/jniLibs/armeabi-v7a/libsonora_core.so`: **11,537,648 bytes**
  - `core/src/main/jniLibs/x86_64/libsonora_core.so`: **15,732,064 bytes**
- **Android debug APK build (`:app:assembleDebug --offline`):** **BUILD SUCCESSFUL in 2m 55s** (`app/build/outputs/apk/debug/app-debug.apk`, **103,714,752 bytes**).
- **Android 17 emulator verification (emulator smoke test, NOT physical hardware):**
  - Target: `Medium_Phone_API_37.0` (`emulator-5554`, `sdk_gphone64_x86_64`, Android 17 / API 37.0).
  - Clean install (`adb -s emulator-5554 install -r app\build\outputs\apk\debug\app-debug.apk`): **Success**.
  - Launch (`monkey -p com.sonora`): PID **5289**; `nativeloader` loaded `lib/x86_64/libsonora_core.so` and `lib/x86_64/libsonora_core_jni.so`: **ok** (0 `FATAL EXCEPTION`, 0 `UnsatisfiedLinkError`, 0 `dlopen failed`).
  - Force-stop + relaunch survival check: PID **5534**; 0 crash/error/linker hits in logcat.
  - Emulator shut down cleanly via `adb -s emulator-5554 emu kill`.
- **Still open (physical hardware / live credentials / future incremental refactors):**
  - Physical Android hardware verification: Bluetooth/USB-DAC audio routing, AudioFocus interruptions, live PoToken WebView resolution, live YouTube/HLS station playback, two-device Connect handoff/volume control, and Listen Together live voice.
  - Rebuilt desktop release executable soak test (`cargo build --release --manifest-path launcher/src-tauri/Cargo.toml --offline`) for live YouTube stations and long `Repeat One` loops.
  - Live `sp_dc` Spotify and Last.fm credential tests (including `LastFm.flush` against live Last.fm API).
  - Removing remaining competing local `App.tsx` refs and mirroring `clearUpcoming` to `api.coreClearUpcoming`.
  - Retiring legacy Kotlin implementations (`PlaybackService.kt`, `AppSettings.kt`, `StreamResolver.kt`, `SpotifyWebPlayer.kt`, `LyricsRepository.kt`) only after physical-device runtime equivalence is demonstrated.
  - Optional secrets requiring user input: `SONORA_KEYSTORE_SHA256` and `keys/desktop-update-ed25519.pem`.

---

## 14. Runtime Dependency Audit, Safe Cutover & Regression Matrix (2026-12-26 12:40 +0530)

### 14.1 Runtime Cutover Map (Verified Production Coupling)

| Component | Lines | `RustCore` refs | Callers | Test files | Native Responsibilities (Keep) | Cutover Status |
|---|---:|---:|---:|---:|---|---|
| `PlaybackService.kt` | 4,296 | 0 | 14 | 4 | ExoPlayer, Media3 `MediaLibrarySession`, foreground service, notifications, AudioFocus, USB/BT routing | OPEN (needs live device pass) |
| `AppSettings.kt` | 1,581 | 0 | 114 | 104 | `SharedPreferences` storage until schema parity verified | OPEN (high blast radius) |
| `StreamResolver.kt` | 2,573 | 0 | 21 | 1 | NewPipeExtractor + PoToken WebView + OkHttp byte probe | OPEN (needs live network/device pass) |
| `SpotifyWebPlayer.kt` | 513 | 0 | 9 | 2 | WebView `sp_dc` cookie source | OPEN (needs live `sp_dc` account test) |
| `LyricsRepository.kt` | 574 | 0 | 6 | 3 | Offline download cache + `LyricsDisk` | OPEN (needs multi-provider timing/offset verification) |
| `LastFm.kt` | 284 | wired | 2+ | 1 (`LastFmTest.kt`) | Persistent offline scrobble queue + mobile password login | **CUT OVER** (`nowPlaying` + `flush` scrobbles via `RustCore`) |
| `ListenBrainz.kt` | 265 | wired | 2+ | 1 | Persistent offline queue + CF recommendations | **CUT OVER** (`signIn` + `playingNow` + single-listen `flush` via `RustCore`) |
| `launcher/src/App.tsx` | ~8,330 | 0 direct | root | 0 | React UI rendering & transient interaction/audio-adapter state | **UNIFIED** (projects `queue`, `queueIndex`, `repeatMode`, `shuffled`, `sleepEndAt`, `playbackEpochRef` strictly from RustCore via 19 `api.core*` cmds + `reconcileQueueSnapshot`/`reconcilePlayerSession`; competing refs/helpers deleted) |

### 14.2 Implemented & Verified (Uncommitted Local)
- **Android social write-path cutover:** `LastFm.kt::flush` now drains queued scrobbles through `RustCore.lastFmScrobble`, and `ListenBrainz.kt::{playingNow,flush}` now route `playing_now` and single queued listens through `RustCore.listenBrainzSubmit` when `RustCore.available` (preserving offline retry queues and batch import).
- **Desktop authoritative playback bridge:** Added 8 thin Tauri commands in `launcher/src-tauri/src/lib.rs` (`core_playback_snapshot`, `core_play_tracks`, `core_next_track`, `core_previous_track`, `core_cycle_repeat`, `core_toggle_shuffle`, `core_set_playback_status`, `core_clear_upcoming`) delegating directly to `state.core`, plus matching `api.core*` wrappers in `launcher/src/api.ts`.
- **Real bug fix caught by new regression suite (`crates/sonora-core/src/contract.rs`):** Moved `missing field` / `invalid` / `expected ` classification ahead of generic `missing ` so `serde_json` payload errors classify as `invalid_input` (not `not_found`).
- **Cross-platform regression tests added:**
  - Host-JVM bridge integration: `core/src/test/java/com/sonora/core/RustCoreRegressionTest.kt` (playback/queue/repeat/shuffle/previous-restart/clear/config round-trip/malformed SponsorBlock/error envelope + epoch).
  - Desktop Tauri core matrix: `launcher/src-tauri/src/state.rs::tests::core_playback_queue_contract_matrix`.
  - Desktop JS parity check: `launcher/src/contract.test.mjs` asserts every `core_*` command in `lib.rs` is exposed in `api.ts`.

### 14.3 Verification (Separated Honestly by Layer)
- **Unit & contract tests:**
  - `cargo test -p sonora-core --offline --lib`: **67 passed, 0 failed, 0 ignored**.
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib`: **14 passed, 0 failed, 1 ignored**.
  - `npm.cmd --prefix launcher test`: **9 passed, 0 failed**.
  - `npm.cmd --prefix launcher run build`: passed (`build:worker && tsc --noEmit && vite build`).
- **Host-JVM JNI bridge integration tests (Windows `sonora_core.dll`, NOT Android hardware):**
  - `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.RustCoreRegressionTest" --tests "com.sonora.core.RustCoreContractTest" --tests "com.sonora.core.RustCoreTest" --tests "com.sonora.data.listenbrainz.ListenBrainzTest" --tests "com.sonora.data.sponsorblock.SponsorBlockTest" :app:compileDebugKotlin --offline --console=plain`: **BUILD SUCCESSFUL in 31s** (XML: **18 passed, 0 failed, 0 skipped**: `RustCoreContractTest` 3, `RustCoreRegressionTest` 2, `RustCoreTest` 2, `ListenBrainzTest` 4, `SponsorBlockTest` 7).
- **Android device / emulator tests:** **NOT EXECUTED** (`adb devices -l` returned 0 connected devices; AVD `Medium_Phone_API_37.0` is available locally).
- **Hygiene:** `git diff --check` exit 0, 0 em dashes, `AudioDsp.kt` and `Cargo.lock` untouched. No commit, push, tag, or release triggered.
- **Note:** Rebuild Android `.so` libraries (`scripts/build-android-core.ps1`) to include the `contract.rs` `missing field` classification fix before packaging a new Android APK.

---

## 13. Final Cutover, SkipSegment Parity & Modular Split Log (2026-12-26 03:46 +0530)

- **`SkipSegment` parity & Kotlin parser retirement:**
  - Extended `sonora-model::SkipSegment` with optional `uuid: Option<String>` and `video_duration_ms: Option<u64>`.
  - Updated `crates/sonora-ytm/src/lyrics.rs` to populate both fields.
  - Retired the duplicate Kotlin JSON parser inside `core/src/main/java/com/sonora/data/sponsorblock/SponsorBlock.kt::parse` in favor of direct `RustCore.sponsorblockParsePrefix(body, videoId)`.
- **Android social cutover:**
  - `LastFm.kt::nowPlaying` now routes through `RustCore.lastFmNowPlaying` when `RustCore.available` (reusing `RustCore.trackJson`).
  - `ListenBrainz.kt::signIn` now validates tokens through `RustCore.listenBrainzValidate` when `RustCore.available`.
- **Oversized-file decomposition & desktop reconciliation:**
  - Extracted `crates/sonora-db/src/types.rs` from `crates/sonora-db/src/lib.rs` (re-exported via `pub use types::*;`).
  - Extracted `launcher/src-tauri/src/media_sources.rs` (29 Tauri commands: podcasts, comments, followed artists/releases, Subsonic, audiobooks, room crypto) from `launcher/src-tauri/src/integrations.rs`, removed unused imports in `integrations.rs`, and updated `generate_handler!` in `launcher/src-tauri/src/lib.rs`.
  - Added pure `launcher/src/state/playbackSync.ts` (`reconcilePlayerSession`) with monotonic epoch rejection and smooth playhead drift preservation, tested in `launcher/src/contract.test.mjs`.
- **Verification (2026-12-26 03:46 +0530):**
  - `cargo test --workspace --offline --lib`: **192 passed, 0 failed, 2 ignored** (all 11 crates); `sonora-launcher` re-verified warning-free (`13 passed, 0 failed, 1 ignored`).
  - `cargo build -p sonora-core --offline`: passed (`sonora_core.dll` rebuilt).
  - `scripts/build-android-core.ps1`: passed (`arm64-v8a`, `armeabi-v7a`, `x86_64`).
  - `npm.cmd --prefix launcher test`: **8/8 passed**; `npm.cmd --prefix launcher run build`: passed.
  - `.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest ... :app:compileDebugKotlin --offline --console=plain`: **BUILD SUCCESSFUL in 54s** (XML: **77 passed, 0 failed, 0 skipped**, including `SponsorBlockTest` 7/7 and `ListenBrainzTest` 4/4).
- **Still open:** Live on-device verification before retiring `PlaybackService.kt`, `AppSettings.kt`, `StreamResolver.kt` (PoToken WebView), `SpotifyWebPlayer.kt`, and `LyricsRepository.kt`; deeper UI splits of `App.tsx`, `PlaybackService.kt`, and `MusicRepository.kt`; optional `SONORA_KEYSTORE_SHA256` and `keys/desktop-update-ed25519.pem`.

---

## 12. Phases 3B-3E & Phase 4 Completion Log (2026-12-26 03:34 +0530)

- **Phase 3B (SponsorBlock privacy parity, Radio, Last.fm, ListenBrainz):**
  - Added `parse_sponsorblock_prefix_response` and `YtmClient::fetch_sponsorblock_by_prefix` in `crates/sonora-ytm/src/lyrics.rs` and `sponsorblock_hash_prefix` (via `ring::digest::SHA256`) in `crates/sonora-core/src/runtime.rs`.
  - Upgraded desktop `launcher/src-tauri/src/integrations.rs::fetch_sponsorblock` to use the exact same privacy-preserving 4-hex SHA-256 hash-prefix lookup instead of sending plaintext `videoID`.
  - Added 10 new actions in `crates/sonora-core/src/ffi.rs`: `sponsorblock_hash_prefix`, `sponsorblock_parse_prefix`, `fetch_sponsorblock`, `fetch_radio_stations`, `lastfm_start_auth`, `lastfm_finish_auth`, `lastfm_now_playing`, `lastfm_scrobble`, `listenbrainz_validate`, `listenbrainz_submit`.
  - Delegated `core/src/main/java/com/sonora/data/sponsorblock/SponsorBlock.kt::hashPrefix` to `RustCore` (retained Kotlin `parse` for `uuid` and `videoDurationMs` fields not present on `SkipSegment`).
- **Phase 3C (Library, Playlists, Folders, Followed Releases, Backup v2, strict `AlbumMatch`):**
  - Wired all 21 library/playlist/folder/release/config/replay/EQ actions in `core/src/main/java/com/sonora/core/RustCore.kt`.
  - Upgraded `core/src/main/java/com/sonora/data/backup/BackupValidation.kt::normalizeBackupForAndroid` to validate desktop `BackupDocument` v1/v2 payloads via RustCore `backup_validate` when `RustCore.available`.
  - Removed all defensive `?: AlbumMatch.*` fallback chains in `core/src/main/java/com/sonora/data/MusicRepository.kt` (`check(RustCore.available)` direct delegation).
- **Phase 3D-3E (100% FFI surface coverage):**
  - Wired all remaining playback/queue/download/audio/local/connect/subsonic and InnerTube/search/browse/home/stream/lyrics/cookie actions into `RustCore.kt` (renamed duplicate `setYtmCookie` overload to `persistYtmCookie`).
  - Result: **136/136** top-level `crates/sonora-core/src/ffi.rs` actions are now wired in `RustCore.kt` (0 unwired).
- **Phase 4 (Test harness & automated CI/local parity gate):**
  - Added `"test": "node --test src/contract.test.mjs"` to `launcher/package.json`.
  - Added automated parity test asserting **0 unwired top-level `ffi.rs` actions** in `RustCore.kt`.
  - Expanded `core/src/test/java/com/sonora/core/RustCoreContractTest.kt` (`phase3aAnd3bHelpersExecuteOverLiveJni`).
- **Android native rebuild:** Rebuilt all 3 ABIs via `scripts/build-android-core.ps1`:
  - `arm64-v8a/libsonora_core.so` (15,789,552 bytes)
  - `armeabi-v7a/libsonora_core.so` (11,534,984 bytes)
  - `x86_64/libsonora_core.so` (15,725,904 bytes)
- **Verification (2026-12-26 03:34 +0530):**
  - `cargo test --workspace --offline --lib`: **192 passed, 0 failed, 2 ignored** (`sonora-audio-core` 6, `sonora-config` 2, `sonora-core` 67, `sonora-db` 12, `sonora-dsp` 5, `sonora-launcher` 13+1i, `sonora-mix` 9, `sonora-model` 3, `sonora-spatial` 2, `sonora-wasapi` 5, `sonora-ytm` 68+1i).
  - `cargo build -p sonora-core --offline`: passed (`sonora_core.dll` rebuilt).
  - `scripts/build-android-core.ps1`: passed for all 3 ABIs.
  - `npm.cmd --prefix launcher test`: **7/7 passed**.
  - `npm.cmd --prefix launcher run build`: passed (`build:worker && tsc --noEmit && vite build`).
  - `.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest ... :app:compileDebugKotlin --offline --console=plain`: **BUILD SUCCESSFUL in 1m 52s** (XML: **73 passed, 0 failed, 0 skipped**).
  - `git diff --check`: exit 0; em-dash count: 0; `AudioDsp.kt` and `Cargo.lock` untouched.
- **Explicitly still open (requires live device verification / major refactors):**
  - Runtime cutover of Android `PlaybackService.kt`, `AppSettings.kt`, `StreamResolver.kt` (PoToken WebView), `SpotifyWebPlayer.kt`, `LyricsRepository.kt`, and `LastFm.kt`/`ListenBrainz.kt` callers onto the newly wired `RustCore` APIs and deletion of legacy Kotlin implementations once verified on-device.
  - Reconciling desktop `launcher/src/App.tsx` local state against `PlayerSessionState` / `PlaybackQueueEngine`.
  - Oversized-file decomposition (`App.tsx`, `integrations.rs`, `sonora-db/src/lib.rs`, `PlaybackService.kt`, `MusicRepository.kt`).

---

## 11. Phase 3A Completion Log (2026-12-26 03:23 +0530)

- **Bug fix (`crates/sonora-core/src/together.rs`):** Fixed `ROOM_CODE_LEN` from `6` to `12`, exported `ROOM_CODE_ALPHABET = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ"`, added `parse_room_code` matching Android `RoomCode.parse` and desktop `crypto.ts`, and updated `is_valid_room_code`.
- **Canonical Rust helpers added (zero new deps):**
  - `crates/sonora-dsp/src/eq.rs`: `GRAPHIC_EQ_PRESETS` (matching `AudioEngine.ts`).
  - `crates/sonora-core/src/account_history.rs`: `should_report_youtube_play`.
  - `crates/sonora-model/src/lib.rs`: Unicode-aware `album_bare_title`, `album_same_title`, `album_from_title`, `album_shares_artist`.
- **Bridges & callers updated:** `crates/sonora-core/src/ffi.rs` (7 new actions + updated 12-char `together_valid_code` test), `launcher/src-tauri/src/lib.rs` (`get_eq_presets`), `core/src/main/java/com/sonora/core/RustCore.kt` (6 wrappers), `core/src/main/java/com/sonora/data/MusicRepository.kt` (`AlbumMatch` calls delegated through `RustCore`).
- **Verification (2026-12-26 03:23 +0530):**
  - `cargo test -p sonora-model -p sonora-dsp -p sonora-core --offline --lib`: `sonora-model` 3/3, `sonora-dsp` 5/5, `sonora-core` 67/67 passed (0 failed, 0 ignored).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib state::tests`: 1/1 passed.
  - `cargo build -p sonora-core --offline`: passed (rebuilt host-JVM `sonora_core.dll`).
  - `node --test launcher/src/contract.test.mjs`: 6/6 passed (added drift guards for `crypto.ts`, `EQ_PRESETS`, and `historyThreshold.ts`).
  - `npm.cmd --prefix launcher run build`: passed.
  - `.\gradlew.bat :shared:jvmTest :core:testDebugUnitTest --tests "com.sonora.core.RustCoreContractTest" --tests "com.sonora.core.RustCoreTest" :app:compileDebugKotlin --offline --console=plain`: BUILD SUCCESSFUL in 44s (XML: `RustCoreContractTest` 2/2, `RustCoreTest` 2/2, `AlbumMatchTest` 4/4, `VideoThumbnailTest` 6/6, `RoomKeyTest` 2/2).
  - `git diff --check`: exit 0; 0 em dashes; `AudioDsp.kt` and `Cargo.lock` untouched.
- **Note:** Rebuild Android `.so` libs (`scripts/build-android-core.ps1`) before packaging a new Android APK. `shared/` files and `MusicRepository.kt` fallback expressions remain until Wave 6-8 removes remaining Kotlin consumers.

---

## 10. Phase 2 Completion Log (2026-12-26 03:17 +0530)

- **Canonical contract (`crates/sonora-core/src/contract.rs`):** Added `CONTRACT_VERSION = 1`, 12 `CoreErrorCode` variants with `is_retryable()`, `ContractError` (including `from_message` and `from_core_error`), backward-compatible `ContractEnvelope<T>` (preserves `ok`, `data`, `error`; adds `v`, `error_info`, optional `epoch`), `ContractDescriptor`, `extract_epoch`, and lock-free `EpochGate`.
- **FFI & JNI (`crates/sonora-core/src/ffi.rs`):** Replaced private `FfiEnvelope` with `ContractEnvelope`, added `_epoch` echo support, and added `"contract_info"` action returning `ContractDescriptor`.
- **Tauri (`launcher/src-tauri/src/{state,lib}.rs`):** Added `map_core_error` helper and `get_core_contract` command returning `ContractDescriptor::current()`.
- **Android (`core/src/main/java/com/sonora/core/RustCore.kt`):** Added typed `CONTRACT_VERSION`, `CoreErrorCode`, `ContractError`, `ContractEnvelope`, `ContractDescriptor`, `ContractResult`, `contractInfo()`, and `dispatchContract(action, payloadJson, epoch)`.
- **Windows TypeScript (`launcher/src/contract.ts`, `types.ts`, `api.ts`):** Added matching constants/types, `isRetryableErrorCode`, `createEpochGuard()`, and `api.getCoreContract()`.
- **Cross-platform contract tests (all passed):**
  - `cargo test -p sonora-core --offline --lib`: 67 passed, 0 failed, 0 ignored (5 new `contract::tests` + updated `ffi::tests`).
  - `cargo test --manifest-path launcher/src-tauri/Cargo.toml --offline --lib state::tests`: 1 passed, 0 failed.
  - `node --test launcher/src/contract.test.mjs`: 3 passed, 0 failed (cross-checks `CONTRACT_VERSION`, all 12 error codes, retryability, and `createEpochGuard` directly against `contract.rs`).
  - `npm.cmd --prefix launcher run build`: passed (`build:worker && tsc --noEmit && vite build`).
  - `.\gradlew.bat :core:testDebugUnitTest --tests "com.sonora.core.RustCoreContractTest" --tests "com.sonora.core.RustCoreTest" :app:compileDebugKotlin --offline --console=plain`: BUILD SUCCESSFUL in 50s (XML: `RustCoreContractTest` 2/2, `RustCoreTest` 2/2).
- **Note:** Android `.so` libraries (`scripts/build-android-core.ps1`) were not rebuilt after Phase 2 yet; rebuild before packaging a new Android APK.
