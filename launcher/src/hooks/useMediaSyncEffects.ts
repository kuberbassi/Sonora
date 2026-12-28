import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { PlayEntry, RadioStation, Track } from "../types";

export type UseMediaSyncEffectsArgs = {
  currentSong: Track | null;
  activeRadio: RadioStation | null;
  playing: boolean;
  effectivePlaying: boolean;
  currentLiked: boolean;
  effectiveCurrentSec: number;
  effectiveDurationSec: number;
  durationSec: number;
  seekEpoch: number;
  playbackSpeed?: number;
  seekSecSynced: (sec: number) => void;
  currentSongRef: React.MutableRefObject<Track | null>;
  activeRadioRef: React.MutableRefObject<RadioStation | null>;
  recordedPlayAtRef: React.MutableRefObject<number>;
  playHeardMsRef: React.MutableRefObject<number>;
  setRecent: React.Dispatch<React.SetStateAction<PlayEntry[]>>;
};

export function useMediaSyncEffects(args: UseMediaSyncEffectsArgs) {
  const {
    currentSong,
    activeRadio,
    playing,
    effectivePlaying,
    currentLiked,
    effectiveCurrentSec,
    effectiveDurationSec,
    durationSec,
    seekEpoch,
    playbackSpeed,
    seekSecSynced,
    currentSongRef,
    activeRadioRef,
    recordedPlayAtRef,
    playHeardMsRef,
    setRecent,
  } = args;

  // Sync Windows tray, Taskbar ThumbBar, SMTC MediaSession, and Discord IPC.
  useEffect(() => {
    const title = activeRadio ? activeRadio.name : currentSong?.title ?? null;
    const artist = activeRadio ? activeRadio.country || "Live radio" : currentSong?.artist ?? null;
    const thumb = activeRadio ? activeRadio.favicon ?? null : currentSong?.thumbnail_url ?? null;

    api
      .updatePlaybackMetadata({
        title,
        artist,
        artwork_url: activeRadio?.favicon ?? currentSong?.thumbnail_url ?? null,
        playing,
        liked: currentLiked,
      })
      .catch(() => {});

    api
      .updateDiscordPresence({
        title,
        artist,
        artworkUrl: thumb,
        playing,
        elapsedMs: Math.round(effectiveCurrentSec * 1000),
        durationMs: Math.round(durationSec * 1000),
        videoId: activeRadio ? null : currentSong?.id ?? null,
      })
      .catch(() => {});

    if ("mediaSession" in navigator && title) {
      navigator.mediaSession.metadata = new MediaMetadata({
        title,
        artist: artist ?? "Sonora",
        album: currentSong?.album_name ?? "Sonora",
        artwork: thumb ? [{ src: thumb, sizes: "544x544", type: "image/jpeg" }] : [],
      });
      navigator.mediaSession.playbackState = playing ? "playing" : "paused";
    }
  }, [
    currentSong?.id,
    currentSong?.title,
    activeRadio?.id,
    playing,
    currentLiked,
    Math.round(durationSec),
    seekEpoch,
  ]);

  const timelineSecond = Math.floor(effectiveCurrentSec);
  useEffect(() => {
    const duration = activeRadio ? 0 : Math.max(0, effectiveDurationSec);
    const position = Math.min(duration, Math.max(0, effectiveCurrentSec));
    api
      .updateMediaPosition(Math.round(position * 1000), Math.round(duration * 1000))
      .catch(() => {});
    if ("mediaSession" in navigator) {
      try {
        if (duration > 0) {
          navigator.mediaSession.setPositionState({
            duration,
            position,
            playbackRate: playbackSpeed || 1,
          });
        } else {
          navigator.mediaSession.setPositionState();
        }
      } catch {}
    }
  }, [timelineSecond, effectiveDurationSec, currentSong?.id, activeRadio?.id, seekEpoch, effectivePlaying, playbackSpeed]);

  useEffect(() => {
    const unlisten = listen<number>("sonora://media-seek", (event) =>
      seekSecSynced(event.payload / 1000),
    );
    try {
      navigator.mediaSession?.setActionHandler("seekto", (event) => {
        if (event.seekTime !== undefined) seekSecSynced(event.seekTime);
      });
    } catch {}
    return () => {
      unlisten.then((dispose) => dispose());
      try {
        navigator.mediaSession?.setActionHandler("seekto", null);
      } catch {}
    };
  }, [seekSecSynced]);

  useEffect(() => {
    let lastRecordedAt = 0;
    let lastHeard = 0;
    let running = false;
    const interval = window.setInterval(() => {
      const track = currentSongRef.current;
      const playedAt = recordedPlayAtRef.current;
      const heard = Math.floor(playHeardMsRef.current);
      if (activeRadioRef.current || !track || !playedAt || heard < 1000 || running) return;
      if (playedAt === lastRecordedAt && heard - lastHeard < 1000) return;
      running = true;
      api
        .recordPlay(track, heard, playedAt)
        .then((recent) => {
          lastRecordedAt = playedAt;
          lastHeard = heard;
          setRecent(recent);
        })
        .catch(() => {})
        .finally(() => {
          running = false;
        });
    }, 30_000);
    return () => window.clearInterval(interval);
  }, [activeRadioRef, currentSongRef, playHeardMsRef, recordedPlayAtRef, setRecent]);
}
