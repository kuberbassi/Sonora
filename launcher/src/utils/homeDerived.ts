import type { DialItem } from "../components/views/home";
import type { RemoteOptimisticState } from "../hooks/useConnectSync";
import type {
  ConnectCTrack,
  ConnectRemoteDevice,
  FollowedArtist,
  PlayEntry,
  Track,
  YtmLibraryBundle,
} from "../types";
import { parseDurationTextSec, type PlaybackContextRef } from "./appHelpers";

export type RemoteParsedState = {
  dev: ConnectRemoteDevice;
  track: Track | null;
  upcoming: Track[];
  playing: boolean;
  buffering: boolean;
  basePosSec: number;
  durSec: number;
  volPct: number;
  shuffle: boolean;
  repeat: "off" | "all" | "one";
  receivedAt: number;
};

export function parseRemoteDeviceState(
  remoteTargetDevice: ConnectRemoteDevice | null,
  remoteOptimistic: RemoteOptimisticState | null,
  localVolume: number,
): RemoteParsedState | null {
  if (!remoteTargetDevice) return null;
  const st = (remoteTargetDevice.state ?? {}) as {
    track?: ConnectCTrack | null;
    queue?: ConnectCTrack[];
    playing?: boolean;
    buffering?: boolean;
    pos?: number;
    volume?: number;
    shuffle?: boolean;
    repeat?: string;
  };
  const opt =
    remoteOptimistic &&
    remoteOptimistic.devId === remoteTargetDevice.id &&
    Date.now() - remoteOptimistic.at < 4500 &&
    !(
      remoteOptimistic.track &&
      st.track?.id === remoteOptimistic.track.id &&
      remoteTargetDevice.received_at >= remoteOptimistic.at
    )
      ? remoteOptimistic
      : null;
  const remoteTrack = opt?.track && opt.track.id !== st.track?.id ? opt.track : st.track;
  const track: Track | null = remoteTrack?.id
    ? {
        id: remoteTrack.id,
        title: remoteTrack.title,
        artist: remoteTrack.artist || "",
        album_name: remoteTrack.album ?? null,
        thumbnail_url: remoteTrack.thumb ?? null,
        duration_text: remoteTrack.length ?? null,
        duration_ms: remoteTrack.length
          ? (parseDurationTextSec(remoteTrack.length) ?? 0) * 1000 || null
          : null,
        is_explicit: false,
      }
    : null;
  const remPlaying = opt?.playing ?? Boolean(st.playing);
  const basePosSec =
    opt?.posSec !== undefined
      ? opt.posSec
      : typeof st.pos === "number"
        ? Math.max(0, st.pos / 1000)
        : 0;
  const durSec = parseDurationTextSec(remoteTrack?.length) ?? 0;
  const volPct =
    opt?.volumePct !== undefined
      ? opt.volumePct
      : typeof st.volume === "number"
        ? Math.round(Math.max(0, Math.min(1, st.volume)) * 100)
        : localVolume;
  const remShuffle = opt?.shuffle ?? Boolean(st.shuffle);
  const remRepeat: "off" | "all" | "one" =
    opt?.repeat ?? (st.repeat === "one" ? "one" : st.repeat === "all" ? "all" : "off");
  const upcoming = (opt?.queue ?? st.queue ?? []).map(
    (entry): Track => ({
      id: entry.id,
      title: entry.title,
      artist: entry.artist || "",
      album_name: entry.album ?? null,
      thumbnail_url: entry.thumb ?? null,
      duration_text: entry.length ?? null,
      duration_ms: entry.length ? (parseDurationTextSec(entry.length) ?? 0) * 1000 || null : null,
      is_explicit: false,
    }),
  );
  return {
    dev: remoteTargetDevice,
    track,
    upcoming,
    playing: remPlaying,
    buffering: Boolean(st.buffering),
    basePosSec,
    durSec,
    volPct,
    shuffle: remShuffle,
    repeat: remRepeat,
    receivedAt: opt ? opt.at : remoteTargetDevice.received_at,
  };
}

export function computeListeningStreak(playTimestamps: number[]): {
  days: number;
  playedToday: boolean;
  todayPlays: number;
} {
  const daySet = new Set<string>();
  const fmtDay = (d: Date) =>
    `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  const todayStr = fmtDay(new Date());
  let todayPlays = 0;
  for (const timestamp of playTimestamps) {
    if (!timestamp) continue;
    const ds = fmtDay(new Date(timestamp));
    daySet.add(ds);
    if (ds === todayStr) todayPlays++;
  }
  if (daySet.size === 0) return { days: 0, playedToday: false, todayPlays: 0 };
  const playedToday = daySet.has(todayStr);
  const cursor = new Date();
  if (!playedToday) {
    cursor.setDate(cursor.getDate() - 1);
    if (!daySet.has(fmtDay(cursor))) {
      return { days: 0, playedToday: false, todayPlays: 0 };
    }
  }
  let days = 0;
  while (daySet.has(fmtDay(cursor))) {
    days++;
    cursor.setDate(cursor.getDate() - 1);
  }
  return { days, playedToday, todayPlays };
}

export function buildCoveredCollectionLookup(
  activeContext: PlaybackContextRef | null,
  effectiveContextId: string | null,
  recentContexts: PlaybackContextRef[],
) {
  const ordered = [
    ...(activeContext && effectiveContextId === activeContext.id ? [activeContext] : []),
    ...recentContexts,
  ];
  const trackIds = new Set<string>();
  const albumIds = new Set<string>();
  const albumTitles = new Set<string>();
  for (const ctx of ordered) {
    for (const tid of ctx.trackIds) {
      if (tid) trackIds.add(tid);
    }
    if (ctx.kind === "album") {
      if (ctx.browseId) albumIds.add(ctx.browseId.toLowerCase());
      if (ctx.title) albumTitles.add(ctx.title.trim().toLowerCase());
    }
  }
  const isCovered = (t: Track): boolean => {
    if (trackIds.has(t.id)) return true;
    if (t.album_id && albumIds.has(t.album_id.toLowerCase())) return true;
    if (t.album_name && albumTitles.has(t.album_name.trim().toLowerCase())) return true;
    return false;
  };
  return { ordered, trackIds, isCovered };
}

export function buildSpeedDialItems(args: {
  recent: PlayEntry[];
  followedArtists: FollowedArtist[];
  ytmLibrary: YtmLibraryBundle | null;
  tasteTracks: Track[];
  coveredCollectionLookup: ReturnType<typeof buildCoveredCollectionLookup>;
}): DialItem[] {
  const { recent, followedArtists, ytmLibrary, tasteTracks, coveredCollectionLookup } = args;
  const items: DialItem[] = [];
  const seenTrackIds = new Set<string>();
  const seenAlbumNames = new Set<string>();
  const seenCollectionIds = new Set<string>();
  const recentTracks = recent.map((r) => r.track);

  const dialArtists = [
    ...followedArtists.map((artist) => ({
      browse_id: artist.browse_id,
      title: artist.name,
      thumbnail_url: artist.thumbnail_url,
    })),
    ...(ytmLibrary?.artists ?? []),
  ];
  for (const art of dialArtists
    .filter((a, index, all) => all.findIndex((other) => other.browse_id === a.browse_id) === index)
    .slice(0, 2)) {
    if (art.browse_id) {
      items.push({
        kind: "artist",
        key: `dial-art-${art.browse_id}`,
        title: art.title,
        subtitle: "Artist",
        cover: art.thumbnail_url ?? null,
        browseId: art.browse_id,
      });
    }
  }

  for (const ctx of coveredCollectionLookup.ordered) {
    if (seenCollectionIds.has(ctx.id) || items.length >= 30) continue;
    if (ctx.kind === "artist") {
      if (ctx.browseId && !items.some((item) => item.kind === "artist" && item.browseId === ctx.browseId)) {
        items.unshift({
          kind: "artist",
          key: `dial-art-${ctx.browseId}`,
          title: ctx.artistName || ctx.title,
          subtitle: "Artist",
          cover: ctx.cover,
          browseId: ctx.browseId,
        });
      }
      continue;
    }
    seenCollectionIds.add(ctx.id);
    items.push({
      kind: "collection",
      key: `dial-ctx-${ctx.id}`,
      ctx,
    });
  }

  recentTracks.forEach((t, idx) => {
    if (seenTrackIds.has(t.id) || coveredCollectionLookup.isCovered(t) || items.length >= 30) return;
    const albKey = t.album_name?.trim().toLowerCase();
    if (albKey && albKey.length > 1 && seenAlbumNames.has(albKey)) return;
    if (albKey && albKey.length > 1) seenAlbumNames.add(albKey);
    seenTrackIds.add(t.id);
    items.push({
      kind: "track",
      key: `dial-rec-${t.id}`,
      track: t,
      list: recentTracks,
      index: idx,
    });
  });

  tasteTracks.forEach((t, idx) => {
    if (seenTrackIds.has(t.id) || coveredCollectionLookup.isCovered(t) || items.length >= 30) return;
    seenTrackIds.add(t.id);
    items.push({
      kind: "track",
      key: `dial-taste-${t.id}`,
      track: t,
      list: tasteTracks,
      index: idx,
    });
  });

  return items;
}
