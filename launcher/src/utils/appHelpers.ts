import type { SwipeToastVariant } from "../components/SwipeToast";
import type { RoomTrack } from "../together/session";
import type {
  ConnectCTrack,
  ShelfItem,
  SpotifySyncLink,
  Track,
} from "../types";

export function toRoomTrack(track: Track | null | undefined): RoomTrack | null {
  if (!track || !/^[A-Za-z0-9_-]{11}$/.test(track.id)) return null;
  return {
    id: track.id,
    title: track.title,
    artist: track.artist,
    thumb: track.thumbnail_url,
    length: track.duration_text,
    album: track.album_name,
  };
}

export function fromRoomTrack(track: RoomTrack): Track {
  const parts = track.length?.split(":").map(Number) ?? [];
  const duration =
    parts.length && parts.every(Number.isFinite)
      ? parts.reduce((total, part) => total * 60 + part, 0) * 1000
      : null;
  return {
    id: track.id,
    title: track.title,
    artist: track.artist,
    thumbnail_url: track.thumb,
    duration_text: track.length,
    duration_ms: duration,
    album_name: track.album,
    is_explicit: false,
  };
}

export const RECENT_CONTEXTS_STORAGE_KEY = "sonora_recent_contexts_v1";

export type PlaybackContextRef = {
  id: string;
  kind: "playlist" | "album" | "artist" | "radio" | "mix";
  title: string;
  subtitle: string;
  cover: string | null;
  playlistId?: string | null;
  browseId?: string | null;
  artistName?: string | null;
  stationUrl?: string | null;
  trackIds: string[];
};

export function isRegularSpotifyPlaylist(s: SpotifySyncLink): boolean {
  const folder = s.folder_name?.split(/\s*[/\\>]\s*/).map((name) => name.trim().toLowerCase()) ?? [];
  const generatedFolder = folder.some((name) => /^(blends?|mix(?:es)?)$/.test(name));
  const generatedBySpotify =
    s.owner_name?.trim().toLowerCase() === "spotify" &&
    /^(daily mix|discover weekly|release radar|daylist|blend\b|.*\b mix\b)/i.test(s.title);
  return !generatedFolder && !generatedBySpotify;
}

export function mixSortRank(title: string): number {
  const lower = title.toLowerCase();
  if (lower.includes("supermix")) return 0;
  const num = title.match(/\b(\d+)\b/);
  if (num) return Number(num[1]);
  if (lower.includes("discover")) return 900;
  if (lower.includes("release radar")) return 901;
  if (lower.includes("replay") || lower.includes("archive")) return 902;
  return 999;
}

export function sortMixItemsByNumber<T extends { title: string }>(items: T[]): T[] {
  return [...items]
    .map((item, idx) => ({ item, idx, rank: mixSortRank(item.title) }))
    .sort((a, b) => (a.rank !== b.rank ? a.rank - b.rank : a.idx - b.idx))
    .map((entry) => entry.item);
}

export function formatRuntimeSummary(tracks: Track[]): string {
  const totalMs = tracks.reduce((sum, t) => sum + Math.max(0, t.duration_ms ?? 0), 0);
  if (totalMs <= 0) return "";
  const totalMins = Math.round(totalMs / 60000);
  const hrs = Math.floor(totalMins / 60);
  const mins = totalMins % 60;
  if (hrs > 0) return mins > 0 ? `${hrs} hr ${mins} min` : `${hrs} hr`;
  return `${Math.max(1, totalMins)} min`;
}

export function cleanShelfArtist(raw?: string | null): string {
  if (!raw) return "";
  const parts = raw
    .split(/\s*[•·]\s*/)
    .map((s) => s.trim())
    .filter(Boolean);
  const filtered = parts.filter((seg) => {
    const lower = seg.toLowerCase();
    if (
      ["song", "video", "single", "ep", "album", "playlist", "podcast", "episode", "artist"].includes(
        lower
      )
    ) {
      return false;
    }
    if (/^\d[\d.,]*\s*[kmb]?\+?\s*(views?|plays?|listeners?|subscribers?|songs?|tracks?)$/i.test(seg)) {
      return false;
    }
    if (/^(19|20)\d{2}$/.test(seg) || /^\d{1,2}:\d{2}(:\d{2})?$/.test(seg)) {
      return false;
    }
    return true;
  });
  return (filtered.length > 0 ? filtered.join(" · ") : raw).trim();
}

export function isArtistCard(item: ShelfItem): boolean {
  if (typeof item.is_artist === "boolean") return item.is_artist;
  return Boolean(item.browse_id?.startsWith("UC") && !item.video_id && !item.playlist_id);
}

export function inferToastVariant(msg: string): SwipeToastVariant {
  const lower = msg.toLowerCase();
  if (
    /failed|error|timed out|timeout|unavailable|invalid|504|502|503|404|403|401|could not|cannot|unable/i.test(
      lower
    )
  ) {
    return "error";
  }
  if (/syncing|fetching|loading|pairing|refreshing|starting/i.test(lower)) {
    return "info";
  }
  return "success";
}

export function parseDurationTextSec(text?: string | null): number | null {
  if (!text) return null;
  const parts = text.trim().split(":").map(Number);
  if (parts.some((n) => !Number.isFinite(n) || n < 0)) return null;
  if (parts.length === 2) return parts[0] * 60 + parts[1];
  if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2];
  return null;
}

export function connectTrack(track: Track): ConnectCTrack {
  return {
    id: track.id,
    title: track.title,
    artist: track.artist,
    thumb: track.thumbnail_url,
    length: track.duration_text,
    album: track.album_name,
  };
}

export function localTrack(track: ConnectCTrack): Track {
  return {
    id: track.id,
    title: track.title,
    artist: track.artist ?? "",
    thumbnail_url: track.thumb,
    duration_text: track.length,
    album_name: track.album,
    is_explicit: false,
  };
}

export function loadStoredContexts(): PlaybackContextRef[] {
  try {
    const raw = window.localStorage.getItem(RECENT_CONTEXTS_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as PlaybackContextRef[]).slice(0, 8) : [];
  } catch {
    return [];
  }
}
