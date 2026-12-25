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
