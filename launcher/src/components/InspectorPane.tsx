import React, { useEffect, useState } from "react";
import { Clock, GripVertical, Infinity as InfinityIcon, ListPlus, Trash2, X } from "lucide-react";
import { ArtistLinks } from "../ArtistLinks";
import { formatDuration, type SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricsBundle, PlayEntry, Track } from "../types";
import { BeautifulLyrics } from "./BeautifulLyrics";
import { CommentsTab } from "./CommentsTab";
import { CoverArt } from "./CoverArt";
import { EmptyState } from "./PageChrome";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";
import { WaveformBars } from "./TransportGlyphs";

export type InspectorTab = "queue" | "history" | "lyrics" | "comments";

function formatRelativePlayedAt(playedAtMs?: number | null): string {
  if (!playedAtMs || playedAtMs <= 0) return "";
  const diffSec = Math.max(0, Math.floor((Date.now() - playedAtMs) / 1000));
  if (diffSec < 60) return "Just now";
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  const days = Math.floor(hrs / 24);
  if (days < 7) return `${days}d ago`;
  return new Date(playedAtMs).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export const InspectorPane: React.FC<{
  tab: InspectorTab;
  onTabChange: (t: InspectorTab) => void;
  onClose: () => void;
  queue: Track[];
  queueIndex: number;
  recent: PlayEntry[];
  currentSong: Track | null;
  playing: boolean;
  engine: SonoraAudioEngine | null;
  nativeAudioActive?: boolean;
  playbackRate?: number;
  positionMs: number;
  durationMs?: number;
  lyrics: LyricsBundle | null;
  lyricsLoading: boolean;
  clockReady: boolean;
  autoPlayRadio: boolean;
  onToggleAutoPlay: () => void;
  onSelectIndex: (idx: number) => void;
  onPlayHistoryIndex: (idx: number) => void;
  onMoveQueue: (from: number, to: number) => void;
  onRemoveQueue: (idx: number) => void;
  onClearQueue: () => void;
  onSaveQueuePlaylist: () => void;
  onSeekMs: (ms: number) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
}> = ({
  tab,
  onTabChange,
  onClose,
  queue,
  queueIndex,
  recent,
  currentSong,
  playing,
  engine,
  nativeAudioActive = false,
  playbackRate = 1,
  positionMs,
  durationMs,
  lyrics,
  lyricsLoading,
  clockReady,
  autoPlayRadio,
  onToggleAutoPlay,
  onSelectIndex,
  onPlayHistoryIndex,
  onMoveQueue,
  onRemoveQueue,
  onClearQueue,
  onSaveQueuePlaylist,
  onSeekMs,
  onOpenArtist,
  onContextMenu,
}) => {
  const [dragFromIdx, setDragFromIdx] = useState<number | null>(null);
  const [dragOverIdx, setDragOverIdx] = useState<number | null>(null);
  const [selectedRow, setSelectedRow] = useState<string | null>(null);
  useEffect(() => setSelectedRow(null), [tab]);
  const rowSelection = (key: string, play: () => void) => ({
    tabIndex: 0,
    "aria-selected": selectedRow === key,
    onClick: () => setSelectedRow(key),
    onDoubleClick: (event: React.MouseEvent) => {
      if ((event.target as HTMLElement).closest("button, a")) return;
      play();
    },
    onKeyDown: (event: React.KeyboardEvent) => {
      if (event.target !== event.currentTarget) return;
      if (event.key === "Enter") { event.preventDefault(); play(); }
      if (event.key === " ") { event.preventDefault(); setSelectedRow(key); }
    },
  });
  const activeTrack = queueIndex >= 0 && queueIndex < queue.length ? queue[queueIndex] : currentSong;
  const upcomingTracks =
    queueIndex >= 0 && queueIndex + 1 < queue.length
      ? queue.slice(queueIndex + 1).map((track, off) => ({ track, index: queueIndex + 1 + off }))
      : [];

  return (
    <aside className="inspector-pane">
      <div className="inspector-head">
        <RubberSegment<InspectorTab>
          size="sm"
          aria-label="Inspector tab"
          value={tab}
          onChange={onTabChange}
          items={[
            { value: "queue", label: "Queue" },
            { value: "history", label: "History" },
            { value: "lyrics", label: "Lyrics" },
            { value: "comments", label: "Chat" },
          ]}
        />
        <button type="button" className="icon-btn" title="Close pane" onClick={onClose}>
          <X size={18} />
        </button>
      </div>

      {tab === "queue" && (
        <div className="inspector-body">
          <div className="queue-actions-bar">
            <span className="autoplay-toggle-wrap" title="AutoPlay similar music when queue ends">
              <InfinityIcon size={16} className={autoPlayRadio ? "is-active" : undefined} aria-hidden="true" />
              <SquishSwitch
                checked={autoPlayRadio}
                onChange={() => onToggleAutoPlay()}
                label=""
                width={38}
                height={20}
                ariaLabel="AutoPlay similar radio when queue ends"
              />
            </span>
            {upcomingTracks.length > 0 && (
              <div className="queue-icon-actions">
                <button
                  type="button"
                  className="icon-btn queue-action-icon-btn"
                  title="Save queue as playlist"
                  aria-label="Save queue as playlist"
                  onClick={() => onSaveQueuePlaylist()}
                >
                  <ListPlus size={16} />
                </button>
                <button
                  type="button"
                  className="icon-btn queue-action-icon-btn is-danger"
                  title="Clear queue"
                  aria-label="Clear queue"
                  onClick={() => onClearQueue()}
                >
                  <Trash2 size={15} />
                </button>
              </div>
            )}
          </div>

          {!activeTrack && upcomingTracks.length === 0 ? (
            <EmptyState compact icon={<ListPlus size={24}/>} title="Nothing in your queue" description="Play a song to start listening, or add tracks to your queue."/>
          ) : (
            <div className="queue-list">
              {activeTrack && (
                <>
                  <div className="inspector-section-kicker">Now playing</div>
                  <div
                    className={`queue-row active${selectedRow === `queue:${activeTrack.queue_item_id ?? `${queueIndex}:${activeTrack.id}`}` ? " is-selected" : ""}`}
                    {...rowSelection(`queue:${activeTrack.queue_item_id ?? `${queueIndex}:${activeTrack.id}`}`, () => { if (queueIndex >= 0) onSelectIndex(queueIndex); })}
                    onContextMenu={(e) => {
                      if (onContextMenu) {
                        e.preventDefault();
                        onContextMenu(e, activeTrack);
                      }
                    }}
                  >
                    <CoverArt
                      src={activeTrack.thumbnail_url}
                      videoId={activeTrack.id}
                      fallbackArtist={activeTrack.artist}
                      title={activeTrack.title}
                      className="queue-art"
                      sizePx={180}
                    />
                    <div className="queue-meta">
                      <div className="track-title">{activeTrack.title}</div>
                      <div className="track-artist" onClick={(e) => e.stopPropagation()}>
                        <ArtistLinks
                          artist={activeTrack.artist}
                          artistId={activeTrack.artist_id}
                          onOpenArtist={onOpenArtist}
                        />
                      </div>
                    </div>
                    <WaveformBars playing={playing} size="sm" />
                  </div>
                </>
              )}

              {upcomingTracks.length > 0 ? (
                <>
                  <div className="inspector-section-kicker" style={{ marginTop: 10 }}>
                    Next up · {upcomingTracks.length}
                  </div>
                  {upcomingTracks.slice(0, 48).map(({ track: t, index: i }) => (
                    <div
                      key={t.queue_item_id ?? `${t.id}-q-${i}`}
                      data-queue-idx={i}
                      className={`queue-row${selectedRow === `queue:${t.queue_item_id ?? `${i}:${t.id}`}` ? " is-selected" : ""}${dragFromIdx === i ? " is-dragging" : ""}${dragOverIdx === i ? " is-drop-target" : ""}`}
                      {...rowSelection(`queue:${t.queue_item_id ?? `${i}:${t.id}`}`, () => onSelectIndex(i))}
                      onContextMenu={(e) => {
                        if (onContextMenu) {
                          e.preventDefault();
                          onContextMenu(e, t);
                        }
                      }}
                    >
                      <span
                        className="queue-drag-handle"
                        title="Drag to reorder"
                        onClick={(e) => e.stopPropagation()}
                        onPointerDown={(e) => {
                          if (e.button !== 0) return;
                          e.preventDefault();
                          e.stopPropagation();
                          const handle = e.currentTarget;
                          handle.setPointerCapture(e.pointerId);
                          let over: number | null = i;
                          setDragFromIdx(i);
                          setDragOverIdx(i);
                          const onMove = (ev: PointerEvent) => {
                            const hit = document.elementFromPoint(ev.clientX, ev.clientY)?.closest<HTMLElement>("[data-queue-idx]");
                            const nextIdx = hit?.dataset.queueIdx !== undefined ? Number(hit.dataset.queueIdx) : null;
                            over = nextIdx !== null && Number.isFinite(nextIdx) ? nextIdx : null;
                            setDragOverIdx(over);
                          };
                          const finish = () => {
                            handle.removeEventListener("pointermove", onMove);
                            handle.removeEventListener("pointerup", finish);
                            handle.removeEventListener("pointercancel", finish);
                            if (over !== null && over !== i && over > queueIndex) {
                              onMoveQueue(i, over);
                            }
                            setDragFromIdx(null);
                            setDragOverIdx(null);
                          };
                          handle.addEventListener("pointermove", onMove);
                          handle.addEventListener("pointerup", finish);
                          handle.addEventListener("pointercancel", finish);
                        }}
                      >
                        <GripVertical size={14} />
                      </span>
                      <CoverArt
                        src={t.thumbnail_url}
                        videoId={t.id}
                        fallbackArtist={t.artist}
                        title={t.title}
                        className="queue-art"
                        sizePx={96}
                      />
                      <div className="queue-meta">
                        <div className="track-title">{t.title}</div>
                        <div className="track-artist" onClick={(e) => e.stopPropagation()}>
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
                        <button
                          type="button"
                          className="icon-btn"
                          title="Remove from queue"
                          onClick={() => onRemoveQueue(i)}
                        >
                          <X size={15} />
                        </button>
                      </div>
                    </div>
                  ))}
                </>
              ) : (
                <div className="inspector-queue-empty-note">
                  {autoPlayRadio
                    ? "AutoPlay will queue similar tracks automatically."
                    : "No upcoming tracks in queue."}
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {tab === "history" && (
        <div className="inspector-body">
          {recent.length === 0 ? (
            <EmptyState compact icon={<Clock size={24}/>} title="No recent listening" description="Songs you play appear here."/>
          ) : (
            <div className="queue-list">
              <div className="inspector-section-kicker">Recently played · {recent.length}</div>
              {recent.map((entry, idx) => {
                const t = entry.track;
                const isCurrent = currentSong?.id === t.id;
                const relTime = formatRelativePlayedAt(entry.played_at_ms);
                return (
                  <div
                    key={`${t.id}-hist-${entry.played_at_ms}-${idx}`}
                    className={`queue-row${isCurrent ? " active" : ""}${selectedRow === `history:${idx}:${t.id}` ? " is-selected" : ""}`}
                    {...rowSelection(`history:${idx}:${t.id}`, () => onPlayHistoryIndex(idx))}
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
                      <div className="track-artist" onClick={(e) => e.stopPropagation()}>
                        <ArtistLinks
                          artist={t.artist}
                          artistId={t.artist_id}
                          onOpenArtist={onOpenArtist}
                        />
                      </div>
                    </div>
                    <span className="track-dur" style={{ fontSize: 11 }}>
                      {relTime ||
                        t.duration_text ||
                        (t.duration_ms ? formatDuration(Math.round(t.duration_ms / 1000)) : "")}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {tab === "lyrics" && (
        <BeautifulLyrics
          trackKey={currentSong?.id}
          durationMs={durationMs}
          clockReady={clockReady}
          lyrics={lyrics}
          loading={lyricsLoading}
          engine={engine}
          nativeActive={nativeAudioActive}
          playbackRate={playbackRate}
          playing={playing}
          fallbackMs={positionMs}
          compact
          onSeekMs={onSeekMs}
        />
      )}

      {tab === "comments" && (
        <div className="inspector-scroll">
          <CommentsTab videoId={currentSong?.id ?? null} />
        </div>
      )}
    </aside>
  );
};
