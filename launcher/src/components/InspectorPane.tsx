import React from "react";
import { ArrowDown, ArrowUp, ListPlus, Trash2, X } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration, type SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricsBundle, SongBio, StreamPlaybackInfo, Track } from "../types";
import { BeautifulLyrics } from "./BeautifulLyrics";
import { CoverArt } from "./CoverArt";
import { FuseButton } from "./FuseButton";
import { HoldButton } from "./HoldButton";
import { SquishSwitch } from "./SquishSwitch";

export type InspectorTab = "queue" | "lyrics" | "about";

export const InspectorPane: React.FC<{
  tab: InspectorTab;
  onTabChange: (t: InspectorTab) => void;
  onClose: () => void;
  queue: Track[];
  queueIndex: number;
  currentSong: Track | null;
  playing: boolean;
  engine: SonoraAudioEngine | null;
  positionMs: number;
  lyrics: LyricsBundle | null;
  lyricsLoading: boolean;
  syncOffsetMs?: number;
  onSyncOffsetChange?: (ms: number) => void;
  artistPhotoUrl?: string | null;
  bio: SongBio | null;
  streamInfo: StreamPlaybackInfo | null;
  autoPlayRadio: boolean;
  onToggleAutoPlay: () => void;
  onSelectIndex: (idx: number) => void;
  onMoveQueue: (from: number, to: number) => void;
  onRemoveQueue: (idx: number) => void;
  onClearQueue: () => void;
  onSaveQueuePlaylist: () => void;
  onSeekMs: (ms: number) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
}> = ({
  tab,
  onTabChange,
  onClose,
  queue,
  queueIndex,
  currentSong,
  playing,
  engine,
  positionMs,
  lyrics,
  lyricsLoading,
  syncOffsetMs,
  onSyncOffsetChange,
  artistPhotoUrl,
  bio,
  streamInfo,
  autoPlayRadio,
  onToggleAutoPlay,
  onSelectIndex,
  onMoveQueue,
  onRemoveQueue,
  onClearQueue,
  onSaveQueuePlaylist,
  onSeekMs,
  onOpenArtist,
  onOpenAlbum,
  onContextMenu,
}) => {
  return (
    <aside className="inspector-pane">
      <div className="inspector-head">
        <div className="seg-group">
          <button
            type="button"
            className={`seg-btn${tab === "queue" ? " active" : ""}`}
            onClick={() => onTabChange("queue")}
          >
            Queue
          </button>
          <button
            type="button"
            className={`seg-btn${tab === "lyrics" ? " active" : ""}`}
            onClick={() => onTabChange("lyrics")}
          >
            Lyrics
          </button>
          <button
            type="button"
            className={`seg-btn${tab === "about" ? " active" : ""}`}
            onClick={() => onTabChange("about")}
          >
            About
          </button>
        </div>
        <button type="button" className="icon-btn" title="Close pane" onClick={onClose}>
          <X size={16} />
        </button>
      </div>

      {tab === "queue" && (
        <div className="inspector-body">
          <div className="queue-actions-bar">
            <SquishSwitch
              checked={autoPlayRadio}
              onChange={() => onToggleAutoPlay()}
              label="AutoPlay"
              width={40}
              height={22}
              ariaLabel="AutoPlay similar radio when queue ends"
            />
            {queue.length > 0 && (
              <div style={{ display: "flex", gap: 6 }}>
                <FuseButton
                  size="sm"
                  label="Save"
                  doneLabel="Saved"
                  icon={<ListPlus size={13} />}
                  undoWindow={2200}
                  onCommit={() => onSaveQueuePlaylist()}
                />
                <HoldButton
                  size="sm"
                  holdTime={550}
                  doneLabel="Cleared"
                  icon={<Trash2 size={13} />}
                  onHold={onClearQueue}
                >
                  Clear
                </HoldButton>
              </div>
            )}
          </div>

          {queue.length === 0 ? (
            <div className="empty-state">
              <p>Queue is empty. Play a song to begin.</p>
            </div>
          ) : (
            <div className="queue-list">
              {queue.map((t, i) => {
                const isActive = i === queueIndex;
                return (
                  <div
                    key={`${t.id}-q-${i}`}
                    className={`queue-row${isActive ? " active" : ""}`}
                    onClick={() => onSelectIndex(i)}
                    onContextMenu={(e) => {
                      if (onContextMenu) {
                        e.preventDefault();
                        onContextMenu(e, t);
                      }
                    }}
                  >
                    <CoverArt
                      src={t.thumbnail_url}
                      videoId={t.id}
                      fallbackArtist={t.artist}
                      title={t.title}
                      className="queue-art"
                      sizePx={180}
                    />
                    <div className="queue-meta">
                      <div className="track-title">{t.title}</div>
                      <div className="track-artist">
                        <ArtistLinks
                          artist={t.artist}
                          artistId={t.artist_id}
                          onOpenArtist={onOpenArtist}
                        />
                      </div>
                    </div>
                    <span className="track-dur" style={{ fontSize: 11 }}>
                      {t.duration_text ||
                        (t.duration_ms ? formatDuration(Math.round(t.duration_ms / 1000)) : "")}
                    </span>
                    <div className="queue-row-btns" onClick={(e) => e.stopPropagation()}>
                      {i > 0 && (
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => onMoveQueue(i, i - 1)}
                        >
                          <ArrowUp size={13} />
                        </button>
                      )}
                      {i < queue.length - 1 && (
                        <button
                          type="button"
                          className="icon-btn"
                          onClick={() => onMoveQueue(i, i + 1)}
                        >
                          <ArrowDown size={13} />
                        </button>
                      )}
                      <button
                        type="button"
                        className="icon-btn"
                        onClick={() => onRemoveQueue(i)}
                      >
                        <X size={13} />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {tab === "lyrics" && (
        <BeautifulLyrics
          lyrics={lyrics}
          loading={lyricsLoading}
          engine={engine}
          playing={playing}
          fallbackMs={positionMs}
          syncOffsetMs={syncOffsetMs}
          onSyncOffsetChange={onSyncOffsetChange}
          compact
          onSeekMs={onSeekMs}
        />
      )}

      {tab === "about" && (
        <div className="inspector-body spotify-npv-stack">
          {currentSong ? (
            <>
              <div className="npv-card">
                <CoverArt
                  src={currentSong.thumbnail_url}
                  videoId={currentSong.id}
                  fallbackArtist={currentSong.artist}
                  title={currentSong.title}
                  className="npv-cover"
                  sizePx={640}
                />
                <div className="npv-meta">
                  <div className="npv-title">{currentSong.title}</div>
                  <div className="settings-desc" style={{ marginTop: 3 }}>
                    <ArtistLinks
                      artist={currentSong.artist}
                      artistId={currentSong.artist_id}
                      onOpenArtist={onOpenArtist}
                    />
                    {currentSong.album_name && currentSong.album_id && onOpenAlbum && (
                      <>
                        <span> · </span>
                        <button
                          type="button"
                          className="artist-link"
                          onClick={() => onOpenAlbum(currentSong.album_name!, currentSong.album_id!)}
                        >
                          {currentSong.album_name}
                        </button>
                      </>
                    )}
                  </div>
                  {streamInfo && (
                    <div className="stream-badge-row" style={{ marginTop: 10 }}>
                      <span className={`quality-pill${streamInfo.lossless ? " lossless" : ""}`}>
                        {streamInfo.source_label}
                      </span>
                      {(streamInfo.sample_rate_hz || engine?.getSampleRateHz()) && (
                        <span className="quality-pill">
                          {Math.round(
                            (streamInfo.sample_rate_hz ?? engine?.getSampleRateHz() ?? 48000) / 1000
                          )}{" "}
                          kHz
                        </span>
                      )}
                    </div>
                  )}
                </div>
              </div>

              <div className="npv-artist-card">
                <div className="npv-artist-media">
                  <CoverArt
                    src={artistPhotoUrl ?? currentSong.thumbnail_url}
                    videoId={artistPhotoUrl ? null : currentSong.id}
                    fallbackArtist={currentSong.artist}
                    title={currentSong.artist}
                    className="npv-artist-bg"
                    artistFallback
                    sizePx={640}
                  />
                  <div className="npv-artist-scrim" />
                  <span className="npv-artist-label">About the artist</span>
                </div>
                <div className="npv-artist-body">
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                    <div className="settings-title" style={{ fontSize: 15 }}>
                      {currentSong.artist.split(",")[0]?.trim() || currentSong.artist}
                    </div>
                    <button
                      type="button"
                      className="pill-btn"
                      style={{ height: 28, padding: "0 12px", fontSize: 11 }}
                      onClick={() =>
                        onOpenArtist(
                          currentSong.artist.split(",")[0]?.trim() || currentSong.artist,
                          currentSong.artist_id
                        )
                      }
                    >
                      View artist
                    </button>
                  </div>
                  {bio ? (
                    <div className="bio-block" style={{ marginTop: 10 }}>
                      <p>{bio.summary}</p>
                      {bio.url && (
                        <a
                          className="bio-link"
                          href={bio.url}
                          target="_blank"
                          rel="noreferrer"
                        >
                          Read more on {bio.source}
                        </a>
                      )}
                    </div>
                  ) : (
                    <p className="settings-desc" style={{ marginTop: 8 }}>
                      Tap "View artist" for full discography, top songs, and artist radio.
                    </p>
                  )}
                </div>
              </div>

              {queueIndex >= 0 && queueIndex + 1 < queue.length && (
                <div className="npv-next-card">
                  <div className="npv-next-head">
                    <span>Next in queue</span>
                    <button
                      type="button"
                      className="artist-link"
                      style={{ fontSize: 11 }}
                      onClick={() => onTabChange("queue")}
                    >
                      Open queue
                    </button>
                  </div>
                  <div
                    className="queue-row"
                    style={{ marginTop: 6 }}
                    onClick={() => onSelectIndex(queueIndex + 1)}
                  >
                    <CoverArt
                      src={queue[queueIndex + 1].thumbnail_url}
                      videoId={queue[queueIndex + 1].id}
                      fallbackArtist={queue[queueIndex + 1].artist}
                      title={queue[queueIndex + 1].title}
                      className="queue-art"
                      sizePx={160}
                    />
                    <div className="queue-meta">
                      <div className="track-title">{queue[queueIndex + 1].title}</div>
                      <div className="track-artist">{queue[queueIndex + 1].artist}</div>
                    </div>
                    <span className="track-dur">
                      {queue[queueIndex + 1].duration_text ||
                        (queue[queueIndex + 1].duration_ms
                          ? formatDuration(Math.round(queue[queueIndex + 1].duration_ms! / 1000))
                          : "")}
                    </span>
                  </div>
                </div>
              )}
            </>
          ) : (
            <div className="empty-state">
              <p>Select a track to inspect audio details</p>
            </div>
          )}
        </div>
      )}
    </aside>
  );
};
