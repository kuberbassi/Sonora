import fs from "node:fs";
import path from "node:path";

// Lightweight size & hygiene ratchet for Sonora (no external deps).
// Keeps refactored files from quietly regrowing past their Batch 26 ceiling.
const ceilings = [
  ["core/src/main/java/com/sonora/playback/PlaybackService.kt", 3850],
  ["launcher/src/App.tsx", 2950],
  ["app/src/main/java/com/sonora/ui/player/PlayerScreen.kt", 2450],
  ["crates/sonora-core/src/ffi.rs", 1500],
  ["crates/sonora-wasapi/src/engine.rs", 1200],
  ["crates/sonora-ytm/src/stream.rs", 1250],
  ["crates/sonora-ytm/src/parse.rs", 1000],
  ["crates/sonora-ytm/src/spotify_matcher.rs", 1050],
  ["crates/sonora-core/src/connect_session.rs", 900],
  ["crates/sonora-core/src/queue.rs", 1050],
  ["crates/sonora-core/src/runtime.rs", 900],
  ["crates/sonora-mix/src/features.rs", 850],
  ["launcher/src-tauri/src/integrations.rs", 900],
  ["launcher/src-tauri/src/audio_proxy.rs", 900],
  ["launcher/src/components/SettingsView.tsx", 800],
  ["app/src/main/java/com/sonora/ui/player/PlayerParts.kt", 1050],
  ["app/src/main/java/com/sonora/ui/player/LyricsView.kt", 950],
  ["app/src/main/java/com/sonora/ui/player/VideoFullScreen.kt", 950],
  ["app/src/main/java/com/sonora/ui/player/PlayerPanes.kt", 800],
  ["app/src/main/java/com/sonora/ui/library/SmartPlaylistScreens.kt", 800],
  ["app/src/main/java/com/sonora/ui/library/LibraryHome.kt", 900],
  ["app/src/main/java/com/sonora/ui/together/TogetherScreen.kt", 600],
  ["app/src/main/java/com/sonora/ui/BottomChrome.kt", 800],
  ["app/src/main/java/com/sonora/ui/wrapped/WrappedSlides.kt", 750],
  ["app/src/main/java/com/sonora/ui/components/Components.kt", 750],
  ["core/src/main/java/com/sonora/data/settings/AppSettings.kt", 420],
];

const root = path.resolve(import.meta.dirname, "..");
let failed = false;

for (const [rel, maxNonEmpty] of ceilings) {
  const full = path.join(root, rel);
  const text = fs.readFileSync(full, "utf8");
  const lines = text.split(/\r?\n/).filter((l) => l.length > 0).length;
  if (lines > maxNonEmpty) {
    console.error(`FAIL size ratchet: ${rel} has ${lines} non-empty lines (ceiling ${maxNonEmpty})`);
    failed = true;
  }
}

if (failed) {
  process.exit(1);
}
console.log(`PASS size ratchet: ${ceilings.length} tracked files within ceiling.`);
