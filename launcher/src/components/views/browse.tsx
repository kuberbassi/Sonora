import React from "react";
import { Bookmark, Check, Radio, Shuffle } from "lucide-react";
import { api } from "../../api";
import {
  cleanShelfArtist,
  formatRuntimeSummary,
  isArtistCard,
  type PlaybackContextRef,
} from "../../utils/appHelpers";
import { CoverArt, upgradeThumbUrl } from "../CoverArt";
import { ShelfCard } from "../ShelfCard";
import { ShelfSection } from "../ShelfSection";
import { TrackRow } from "../TrackRow";
import { TransportPauseGlyph, TransportPlayGlyph } from "../TransportGlyphs";
import { WarmTooltip } from "../WarmTooltip";
import type { BrowsePage, ShelfItem, Track, YtmLibraryBundle } from "../../types";

export type BrowseDetailState = {
  title: string;
  browseId?: string | null;
  initialThumb?: string | null;
  artist?: string | null;
  page: BrowsePage | null;
};

type BrowseViewProps = {
  browseDetail: BrowseDetailState;
  ytmSignedIn: boolean;
  busy: boolean;
  compactRows: boolean;
  effectiveContextId: string | null;
  effectivePlaying: boolean;
  effectiveShuffled: boolean;
  currentSongId: string | null;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  downloadingIds: Set<string>;
  onSetArtworkLightbox: (box: { url: string; title: string; subtitle?: string }) => void;
  onTogglePlay: () => void;
  onPlayList: (tracks: Track[], index: number, opts?: { context?: PlaybackContextRef }) => void;
  onPlayShuffled: (tracks: Track[], context: PlaybackContextRef) => void;
  onStartRadioFor: (track: Track) => void;
  onSetBrowseDetail: React.Dispatch<React.SetStateAction<BrowseDetailState | null>>;
  onSetYtmLibrary: (lib: YtmLibraryBundle) => void;
  onSetBusy: (busy: boolean) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (artist: string, browseId?: string | null) => void;
  onOpenBrowse: (title: string, browseId: string) => void;
  onDownload: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  onOpenTrackMenu: (e: React.MouseEvent, track: Track) => void;
  onOpenCollectionMenu: (e: React.MouseEvent, item: ShelfItem) => void;
  onOpenShelfItem: (item: ShelfItem) => void;
  onPlayShelfItem: (item: ShelfItem) => void;
  onNotify: (msg: string) => void;
};

export const BrowseView: React.FC<BrowseViewProps> = ({
  browseDetail,
  ytmSignedIn,
  busy,
  compactRows,
  effectiveContextId,
  effectivePlaying,
  effectiveShuffled,
  currentSongId,
  likedIds,
  downloadedIds,
  downloadingIds,
  onSetArtworkLightbox,
  onTogglePlay,
  onPlayList,
  onPlayShuffled,
  onStartRadioFor,
  onSetBrowseDetail,
  onSetYtmLibrary,
  onSetBusy,
  onToggleLike,
  onOpenArtist,
  onOpenBrowse,
  onDownload,
  onAddToPlaylist,
  onOpenTrackMenu,
  onOpenCollectionMenu,
  onOpenShelfItem,
  onPlayShelfItem,
  onNotify,
}) => {
  const heroArt =
    browseDetail.initialThumb ??
    browseDetail.page?.thumbnail_url ??
    browseDetail.page?.tracks[0]?.thumbnail_url;

  return (
    <div className="view-enter">
      <div className="detail-banner">
        <div className="detail-banner-backdrop">
          {heroArt && (
            <img
              className="detail-banner-blur"
              src={upgradeThumbUrl(heroArt, 720)!}
              alt=""
              aria-hidden="true"
            />
          )}
          <div className="detail-banner-scrim" />
        </div>
        <div className="detail-hero">
          <button
            type="button"
            className="detail-cover-btn"
            title="View full artwork"
            onClick={() => {
              if (heroArt) {
                onSetArtworkLightbox({
                  url: upgradeThumbUrl(heroArt, 1200) || heroArt,
                  title: browseDetail.title,
                  subtitle: browseDetail.page?.subtitle ?? undefined,
                });
              }
            }}
          >
            <CoverArt
              src={heroArt}
              fallbackArtist={browseDetail.artist ?? ""}
              title={browseDetail.title}
              className="detail-cover"
              sizePx={720}
            />
          </button>
          <div className="detail-meta">
            <span className="detail-kind">Collection</span>
            <h1 className="hero-title">{browseDetail.title}</h1>
            <p className="settings-desc">
              {browseDetail.page?.subtitle ||
                (browseDetail.page ? `${browseDetail.page.tracks.length} songs` : "Loading tracks")}
            </p>
            {browseDetail.page && browseDetail.page.tracks.length > 0 && (() => {
              const brCtxId = `album:${browseDetail.browseId ?? browseDetail.title}`;
              const isBrActive = effectiveContextId === brCtxId;
              const isBrPlaying = isBrActive && effectivePlaying;
              const brCtx: PlaybackContextRef = {
                id: brCtxId,
                kind: "album",
                title: browseDetail.title,
                subtitle:
                  browseDetail.artist ||
                  browseDetail.page?.subtitle ||
                  `${browseDetail.page.tracks.length} songs`,
                cover: heroArt ?? null,
                browseId: browseDetail.browseId ?? null,
                trackIds: browseDetail.page.tracks.map((tr) => tr.id),
              };
              return (
                <div className="detail-actions">
                  <button
                    type="button"
                    className="hero-play-orb"
                    aria-label={isBrPlaying ? "Pause collection" : "Play collection"}
                    onClick={() => {
                      if (isBrActive) onTogglePlay();
                      else onPlayList(browseDetail.page!.tracks, 0, { context: brCtx });
                    }}
                  >
                    {isBrPlaying ? (
                      <TransportPauseGlyph size={21} />
                    ) : (
                      <TransportPlayGlyph size={21} />
                    )}
                  </button>
                  <WarmTooltip label="Shuffle play">
                    <button
                      type="button"
                      className={`hero-action-orb${effectiveShuffled && isBrActive ? " is-active" : ""}`}
                      aria-label="Shuffle play"
                      onClick={() => onPlayShuffled(browseDetail.page!.tracks, brCtx)}
                    >
                      <Shuffle size={16} />
                    </button>
                  </WarmTooltip>
                  <WarmTooltip label="Start radio">
                    <button
                      type="button"
                      className="hero-action-orb"
                      aria-label="Start radio"
                      onClick={() => onStartRadioFor(browseDetail.page!.tracks[0])}
                    >
                      <Radio size={16} />
                    </button>
                  </WarmTooltip>
                  {ytmSignedIn && browseDetail.page.playlist_id && (
                    <WarmTooltip
                      label={browseDetail.page.is_saved ? "Saved in library" : "Save to library"}
                    >
                      <button
                        type="button"
                        className={`hero-action-orb${browseDetail.page.is_saved ? " is-active" : ""}`}
                        aria-pressed={Boolean(browseDetail.page.is_saved)}
                        aria-label={
                          browseDetail.page.is_saved ? "Saved in library" : "Save to library"
                        }
                        onClick={async () => {
                          const pid = browseDetail.page!.playlist_id!;
                          const nextSaved = !browseDetail.page!.is_saved;
                          try {
                            await api.toggleSaveCollection(pid, nextSaved);
                            onSetBrowseDetail((prev) =>
                              prev && prev.page
                                ? { ...prev, page: { ...prev.page, is_saved: nextSaved } }
                                : prev
                            );
                            api.fetchYtmLibrary().then(onSetYtmLibrary).catch(() => {});
                            onNotify(
                              nextSaved
                                ? "Saved to YouTube Music library"
                                : "Removed from YouTube Music library"
                            );
                          } catch (e) {
                            onNotify(String(e));
                          }
                        }}
                      >
                        {browseDetail.page.is_saved ? <Check size={16} /> : <Bookmark size={16} />}
                      </button>
                    </WarmTooltip>
                  )}
                </div>
              );
            })()}
          </div>
        </div>
      </div>

      {browseDetail.page && browseDetail.page.tracks.length > 0 && (
        <>
          <div className={`track-table-head${compactRows ? " compact" : ""}`}>
            <span className="track-table-head-num">#</span>
            <span className="track-table-head-spacer" />
            <span className="track-table-head-title">Title</span>
            <span className="track-table-head-album">Album</span>
            <span className="track-table-head-actions" />
            <span className="track-table-head-dur">Time</span>
          </div>
          <div className="track-list">
            {browseDetail.page.tracks.map((t, idx) => (
              <TrackRow
                key={`${t.id}-${idx}`}
                index={idx}
                track={t}
                active={currentSongId === t.id}
                liked={likedIds.has(t.id)}
                downloaded={downloadedIds.has(t.id)}
                downloading={downloadingIds.has(t.id)}
                compact={compactRows}
                showAlbum
                onPlay={() =>
                  onPlayList(browseDetail.page!.tracks, idx, {
                    context: {
                      id: `album:${browseDetail.browseId ?? browseDetail.title}`,
                      kind: "album",
                      title: browseDetail.title,
                      subtitle: browseDetail.page?.subtitle ?? "Album",
                      cover: heroArt ?? null,
                      browseId: browseDetail.browseId,
                      trackIds: browseDetail.page!.tracks.map((tr) => tr.id),
                    },
                  })
                }
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenBrowse}
                onDownload={() => onDownload(t)}
                onAddToPlaylist={() => onAddToPlaylist(t)}
                onContextMenu={onOpenTrackMenu}
              />
            ))}
          </div>
          <div className="collection-footer" style={{ marginBottom: 28 }}>
            {[
              `${browseDetail.page.tracks.length} songs`,
              formatRuntimeSummary(browseDetail.page.tracks),
            ]
              .filter(Boolean)
              .join(" · ")}
          </div>
        </>
      )}

      {browseDetail.page?.sections.map((sec, si) => (
        <ShelfSection key={`bsec-${si}`} title={sec.title || "Related"} layout="carousel">
          {sec.items.map((item, j) => {
            const artistCard = isArtistCard(item);
            return (
              <ShelfCard
                key={`${item.title}-${j}`}
                title={item.title}
                onContextMenu={(e) => onOpenCollectionMenu(e, item)}
                subtitle={item.subtitle}
                coverUrl={item.thumbnail_url}
                videoId={item.video_id}
                fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                round={artistCard}
                artistFallback={artistCard}
                sizePx={480}
                onOpen={() => onOpenShelfItem(item)}
                onPlay={() => onPlayShelfItem(item)}
              />
            );
          })}
        </ShelfSection>
      ))}

      {browseDetail.page?.continuation && (
        <div style={{ marginTop: 18, display: "flex", justifyContent: "center" }}>
          <button
            type="button"
            className="pill-btn"
            disabled={busy}
            onClick={async () => {
              const tok = browseDetail.page?.continuation;
              if (!tok) return;
              onSetBusy(true);
              try {
                const more = await api.browseYtmContinuation(tok);
                onSetBrowseDetail((prev) =>
                  prev && prev.page
                    ? {
                        ...prev,
                        page: {
                          ...prev.page,
                          tracks: [...prev.page.tracks, ...more.tracks],
                          sections: [...prev.page.sections, ...more.sections],
                          continuation: more.continuation ?? null,
                        },
                      }
                    : prev
                );
              } catch (e) {
                onNotify(String(e));
              } finally {
                onSetBusy(false);
              }
            }}
          >
            Load more
          </button>
        </div>
      )}
    </div>
  );
};
