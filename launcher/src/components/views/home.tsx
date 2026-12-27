import React from "react";
import { ChevronLeft, ChevronRight, Flame, ListMusic, Shuffle } from "lucide-react";
import { api } from "../../api";
import {
  cleanShelfArtist,
  isArtistCard,
  sortMixItemsByNumber,
  type PlaybackContextRef,
} from "../../utils/appHelpers";
import { CoverArt } from "../CoverArt";
import { EmptyState } from "../PageChrome";
import { RubberSegment } from "../RubberSegment";
import { EditorialMixArtwork, ShelfCard } from "../ShelfCard";
import { ShelfSection } from "../ShelfSection";
import { TrackRow } from "../TrackRow";
import { TransportPauseGlyph, TransportPlayGlyph, WaveformBars } from "../TransportGlyphs";
import type {
  AccountProfile,
  BrowsePage,
  GeneratedMix,
  PlayEntry,
  PlaylistSummary,
  RadioStation,
  ShelfItem,
  SpotifyMix,
  SpotifySyncLink,
  Track,
} from "../../types";

export type DialItem =
  | {
      kind: "artist";
      key: string;
      title: string;
      subtitle: string;
      cover: string | null;
      browseId: string;
    }
  | {
      kind: "collection";
      key: string;
      ctx: PlaybackContextRef;
    }
  | {
      kind: "track";
      key: string;
      track: Track;
      list: Track[];
      index: number;
    };

type HomeViewProps = {
  profile: AccountProfile | null;
  currentSong: Track | null;
  effectivePlaying: boolean;
  effectiveContextId: string | null;
  recent: PlayEntry[];
  dailyMixes: GeneratedMix[];
  likedTracks: Track[];
  sortedLiked: Track[];
  likedHeader: React.ReactNode;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  downloadingIds: Set<string>;
  compactRows: boolean;
  tasteTracks: Track[];
  homeChip: "all" | "recents" | "liked" | "playlists";
  listeningStreak: { days: number; playedToday: boolean; todayPlays: number };
  spotifyMixes: SpotifyMix[];
  spotifySyncs: SpotifySyncLink[];
  spotifySyncByLocalId: Map<string, SpotifySyncLink>;
  ytmMixesPage: BrowsePage | null;
  homePage: BrowsePage | null;
  playlists: PlaylistSummary[];
  ytmPlaylistCards: React.ReactNode[];
  speedDialItems: DialItem[];
  speedDialPage: number;
  speedDialPagerRef: React.RefObject<HTMLDivElement | null>;
  speedDialDragRef: React.MutableRefObject<{ x: number; left: number; dragged: boolean } | null>;
  speedDialSuppressClick: React.MutableRefObject<boolean>;
  selectedDialKey: string | null;
  onSetSpeedDialPage: (page: number) => void;
  onSetSelectedDialKey: (key: string | null) => void;
  onSetHomeChip: (chip: "all" | "recents" | "liked" | "playlists") => void;
  onSetLikedTracks: (tracks: Track[]) => void;
  onTogglePlay: () => void;
  onPlayList: (
    tracks: Track[],
    index: number,
    opts?: { context?: PlaybackContextRef | null }
  ) => void;
  onPlayShuffled: (tracks: Track[], context?: PlaybackContextRef) => void;
  onOpenReplay: () => void;
  onOpenSpotifyMixOrPlaylist: (mix: SpotifyMix) => Promise<void> | void;
  onOpenDailyMix: (mix: GeneratedMix) => void;
  onResolveGeneratedMix: (id: string) => Promise<GeneratedMix | null>;
  onOpenLocalPlaylist: (
    id: string,
    meta?: { name?: string; cover_url?: string | null; source?: string | null }
  ) => Promise<void> | void;
  onOpenPlaylistContextMenu: (e: React.MouseEvent, playlist: PlaylistSummary) => void;
  onOpenMixFallbackMenu: (e: React.MouseEvent, mix: SpotifyMix) => void;
  onOpenDailyMixContextMenu: (e: React.MouseEvent, mix: GeneratedMix, cover: string | null) => void;
  onOpenCollectionMenu: (e: React.MouseEvent, item: ShelfItem) => void;
  onOpenTrackMenu: (e: React.MouseEvent, track: Track) => void;
  onOpenArtist: (name: string, browseId?: string | null) => void;
  onOpenBrowse: (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    initialThumb?: string | null,
    artist?: string | null
  ) => Promise<void> | void;
  onOpenTrackAlbum: (track: Track) => Promise<void> | void;
  onOpenShelfItem: (item: ShelfItem) => void;
  onPlayShelfItem: (item: ShelfItem) => Promise<void> | void;
  onPlayRadioStation: (station: RadioStation) => Promise<void> | void;
  onToggleLike: (track: Track) => void;
  onDownload: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  onNotify: (msg: string) => void;
};

export const HomeView: React.FC<HomeViewProps> = ({
  profile,
  currentSong,
  effectivePlaying,
  effectiveContextId,
  recent,
  dailyMixes,
  likedTracks,
  sortedLiked,
  likedHeader,
  likedIds,
  downloadedIds,
  downloadingIds,
  compactRows,
  tasteTracks,
  homeChip,
  listeningStreak,
  spotifyMixes,
  spotifySyncs,
  spotifySyncByLocalId,
  ytmMixesPage,
  homePage,
  playlists,
  ytmPlaylistCards,
  speedDialItems,
  speedDialPage,
  speedDialPagerRef,
  speedDialDragRef,
  speedDialSuppressClick,
  selectedDialKey,
  onSetSpeedDialPage,
  onSetSelectedDialKey,
  onSetHomeChip,
  onSetLikedTracks,
  onTogglePlay,
  onPlayList,
  onPlayShuffled,
  onOpenReplay,
  onOpenSpotifyMixOrPlaylist,
  onOpenDailyMix,
  onResolveGeneratedMix,
  onOpenLocalPlaylist,
  onOpenPlaylistContextMenu,
  onOpenMixFallbackMenu,
  onOpenDailyMixContextMenu,
  onOpenCollectionMenu,
  onOpenTrackMenu,
  onOpenArtist,
  onOpenBrowse,
  onOpenTrackAlbum,
  onOpenShelfItem,
  onPlayShelfItem,
  onPlayRadioStation,
  onToggleLike,
  onDownload,
  onAddToPlaylist,
  onNotify,
}) => (
  <div className="view-enter">
    <div className="home-metal-hero">
      <div className="home-metal-rule" />
      <div className="home-metal-eyebrow">
        {(() => {
          const h = new Date().getHours();
          return h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
        })()}
      </div>
      <h1 className="home-metal-title">{profile ? profile.name.split(" ")[0] : "Sonora"}</h1>
      <div className="home-metal-actions">
        <button
          type="button"
          className="metal-cta-pill"
          onClick={() => {
            if (currentSong) {
              if (!effectivePlaying) onTogglePlay();
            } else if (recent.length > 0) {
              onPlayList(
                recent.map((r) => r.track),
                0
              );
            } else if (dailyMixes[0]?.tracks.length) {
              onPlayList(dailyMixes[0].tracks, 0);
            } else if (likedTracks.length > 0) {
              onPlayList(likedTracks, 0);
            }
          }}
        >
          <TransportPlayGlyph size={15} />
          <span>Continue listening</span>
        </button>
        <button
          type="button"
          className="metal-circle-action"
          title="Shuffle library"
          aria-label="Shuffle library"
          onClick={() => {
            const pool =
              recent.length > 0
                ? recent.map((r) => r.track)
                : dailyMixes[0]?.tracks ?? likedTracks;
            if (pool.length > 0) onPlayShuffled(pool);
          }}
        >
          <Shuffle size={15} />
        </button>
        {listeningStreak.days > 0 && (
          <button
            type="button"
            className={`metal-streak-pill${listeningStreak.playedToday ? " is-lit" : ""}`}
            title="Open listening stats & Wrapped"
            onClick={onOpenReplay}
          >
            <Flame size={14} className="metal-streak-icon" />
            <span>
              {listeningStreak.days} {listeningStreak.days === 1 ? "day" : "days"} streak
            </span>
            {listeningStreak.todayPlays > 0 && (
              <span className="metal-streak-meta">· {listeningStreak.todayPlays} today</span>
            )}
          </button>
        )}
      </div>
    </div>

    <div className="home-filter-strip">
      <RubberSegment<"all" | "recents" | "liked" | "playlists">
        size="sm"
        equalSlots={false}
        aria-label="Home filter"
        value={homeChip}
        onChange={async (id) => {
          onSetHomeChip(id);
          if (id === "liked") onSetLikedTracks(await api.listLiked());
        }}
        items={[
          { value: "all", label: "For you" },
          { value: "playlists", label: "Playlists" },
          { value: "liked", label: "Liked songs" },
        ]}
      />
    </div>

    {homeChip === "all" && recent.length === 0 && (spotifyMixes.length > 0 || dailyMixes.length > 0) && (() => {
      const featured: Array<{
        key: string;
        kicker: string;
        title: string;
        subtitle: string;
        cover: string | null;
        onOpen: () => void;
        onPlay: () => void;
      }> = [];
      if (spotifyMixes[0]) {
        const sm = spotifyMixes[0];
        featured.push({
          key: `feat-sp-${sm.id}`,
          kicker: "Spotify mix",
          title: sm.title,
          subtitle: sm.description || "Personalized mix",
          cover: sm.cover_url ?? null,
          onOpen: () => void onOpenSpotifyMixOrPlaylist(sm),
          onPlay: () => void onOpenSpotifyMixOrPlaylist(sm),
        });
      }
      const dm = dailyMixes[0];
      if (dm) {
        const dmCover = dm.tracks.find((t) => Boolean(t.thumbnail_url))?.thumbnail_url ?? null;
        featured.push({
          key: `feat-dm-${dm.id}`,
          kicker: "Daily rotation",
          title: dm.title,
          subtitle: dm.subtitle,
          cover: dmCover,
          onOpen: () => onOpenDailyMix(dm),
          onPlay: () => onPlayList(dm.tracks, 0),
        });
      } else if (tasteTracks[0]) {
        const tt = tasteTracks[0];
        featured.push({
          key: `feat-taste-${tt.id}`,
          kicker: "Top pick for you",
          title: tt.title,
          subtitle: tt.artist,
          cover: tt.thumbnail_url ?? null,
          onOpen: () => onPlayList(tasteTracks, 0),
          onPlay: () => onPlayList(tasteTracks, 0),
        });
      }
      if (featured.length === 0) return null;
      return (
        <div className="editorial-picks-grid">
          {featured.slice(0, 2).map((card) => (
            <div
              key={card.key}
              role="button"
              tabIndex={0}
              className="editorial-pick-card"
              onClick={card.onOpen}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  card.onOpen();
                }
              }}
            >
              {card.cover && <img src={card.cover} alt="" className="editorial-pick-blur" />}
              <CoverArt
                src={card.cover}
                title={card.title}
                className="editorial-pick-cover"
                sizePx={240}
              />
              <div className="editorial-pick-meta">
                <div className="editorial-pick-kicker">{card.kicker}</div>
                <div className="editorial-pick-title">{card.title}</div>
                <div className="editorial-pick-sub">{card.subtitle}</div>
              </div>
              <button
                type="button"
                className="editorial-pick-play"
                aria-label={`Play ${card.title}`}
                onClick={(e) => {
                  e.stopPropagation();
                  card.onPlay();
                }}
              >
                <TransportPlayGlyph size={16} />
              </button>
            </div>
          ))}
        </div>
      );
    })()}

    {(homeChip === "all" || homeChip === "recents") && speedDialItems.length > 0 && (() => {
      const perPage = 10;
      const pageCount = Math.max(1, Math.min(3, Math.ceil(speedDialItems.length / perPage)));
      const clampedPage = Math.min(speedDialPage, pageCount - 1);
      return (
        <section className="section-block">
          <div className="metal-section-head">
            <h2 className="section-heading">Speed dial</h2>
            <span className="metal-section-rule" />
            {pageCount > 1 && (
              <div className="shelf-navigation">
                <button
                  className="shelf-nav-btn"
                  type="button"
                  aria-label="Previous speed dial page"
                  disabled={clampedPage === 0}
                  onClick={() => {
                    const el = speedDialPagerRef.current;
                    if (el) {
                      el.scrollTo({
                        left: (clampedPage - 1) * (el.clientWidth + 20),
                        behavior: "smooth",
                      });
                    }
                  }}
                >
                  <ChevronLeft size={17} />
                </button>
                <div className="speed-dial-dots" role="tablist" aria-label="Speed dial pages">
                  {Array.from({ length: pageCount }, (_, pi) => (
                    <button
                      key={pi}
                      type="button"
                      role="tab"
                      aria-selected={clampedPage === pi}
                      aria-label={`Speed dial page ${pi + 1}`}
                      className={`speed-dial-dot${clampedPage === pi ? " is-active" : ""}`}
                      onClick={() => {
                        const el = speedDialPagerRef.current;
                        if (el) {
                          el.scrollTo({
                            left: pi * (el.clientWidth + 20),
                            behavior: "smooth",
                          });
                        }
                      }}
                    />
                  ))}
                </div>
                <button
                  className="shelf-nav-btn"
                  type="button"
                  aria-label="Next speed dial page"
                  disabled={clampedPage === pageCount - 1}
                  onClick={() => {
                    const el = speedDialPagerRef.current;
                    if (el) {
                      el.scrollTo({
                        left: (clampedPage + 1) * (el.clientWidth + 20),
                        behavior: "smooth",
                      });
                    }
                  }}
                >
                  <ChevronRight size={17} />
                </button>
              </div>
            )}
          </div>
          <div
            className="speed-dial-pager"
            ref={speedDialPagerRef}
            onScroll={(e) =>
              onSetSpeedDialPage(
                Math.round(e.currentTarget.scrollLeft / (e.currentTarget.clientWidth + 20))
              )
            }
            onWheel={(e) => {
              if (e.shiftKey && !e.deltaX) e.currentTarget.scrollLeft += e.deltaY;
            }}
            onPointerDown={(e) => {
              if (e.pointerType !== "mouse" || e.button !== 0) return;
              speedDialSuppressClick.current = false;
              speedDialDragRef.current = {
                x: e.clientX,
                left: e.currentTarget.scrollLeft,
                dragged: false,
              };
            }}
            onPointerMove={(e) => {
              const drag = speedDialDragRef.current;
              if (!drag || !e.buttons) return;
              const delta = e.clientX - drag.x;
              if (Math.abs(delta) < 7 && !drag.dragged) return;
              drag.dragged = true;
              e.currentTarget.setPointerCapture(e.pointerId);
              e.currentTarget.classList.add("is-dragging");
              e.currentTarget.scrollLeft = drag.left - delta;
            }}
            onPointerUp={(e) => {
              const drag = speedDialDragRef.current;
              speedDialDragRef.current = null;
              const el = e.currentTarget;
              el.classList.remove("is-dragging");
              if (drag?.dragged) {
                speedDialSuppressClick.current = true;
                el.scrollTo({
                  left:
                    Math.round(el.scrollLeft / (el.clientWidth + 20)) * (el.clientWidth + 20),
                  behavior: "smooth",
                });
              }
            }}
            onPointerCancel={(e) => {
              speedDialDragRef.current = null;
              e.currentTarget.classList.remove("is-dragging");
            }}
            onDragStart={(e) => e.preventDefault()}
            onClickCapture={(e) => {
              if (speedDialSuppressClick.current) {
                e.stopPropagation();
                e.preventDefault();
                speedDialSuppressClick.current = false;
              }
            }}
          >
            {Array.from({ length: pageCount }, (_, pi) => (
              <div className="speed-dial-page" key={pi}>
                <div className="speed-dial-grid">
                  {speedDialItems.slice(pi * perPage, (pi + 1) * perPage).map((item) => {
                    if (item.kind === "artist") {
                      const isSel = selectedDialKey === item.key;
                      const isArtistPlaying =
                        effectiveContextId === `artist:${item.browseId}` ||
                        Boolean(
                          currentSong &&
                            currentSong.artist.toLowerCase().includes(item.title.toLowerCase())
                        );
                      return (
                        <div
                          key={item.key}
                          role="button"
                          tabIndex={0}
                          className={`speed-dial-tile is-artist${isSel ? " is-selected" : ""}${isArtistPlaying ? " is-playing" : ""}`}
                          onClick={() => {
                            onSetSelectedDialKey(item.key);
                            onOpenArtist(item.title, item.browseId);
                          }}
                          onKeyDown={(e) => {
                            if (
                              e.target === e.currentTarget &&
                              (e.key === "Enter" || e.key === " ")
                            ) {
                              e.preventDefault();
                              onOpenArtist(item.title, item.browseId);
                            }
                          }}
                        >
                          <div className="speed-dial-artist-orb">
                            <CoverArt
                              src={item.cover}
                              title={item.title}
                              className="speed-dial-artist-img"
                              round
                              artistFallback
                              sizePx={420}
                            />
                            <button
                              type="button"
                              className={`speed-dial-play${isArtistPlaying ? " is-visible" : ""}`}
                              aria-label={`${isArtistPlaying && effectivePlaying ? "Pause" : "Play"} ${item.title}`}
                              onClick={(e) => {
                                e.stopPropagation();
                                if (isArtistPlaying) onTogglePlay();
                                else {
                                  void onPlayShelfItem({
                                    title: item.title,
                                    thumbnail_url: item.cover,
                                    browse_id: item.browseId,
                                    subtitle: "Artist",
                                    is_explicit: false,
                                    is_artist: true,
                                  });
                                }
                              }}
                            >
                              {isArtistPlaying && effectivePlaying ? (
                                <TransportPauseGlyph size={17} />
                              ) : (
                                <TransportPlayGlyph size={17} />
                              )}
                            </button>
                            {isArtistPlaying && (
                              <span className="speed-dial-artist-wave">
                                <WaveformBars playing={effectivePlaying} size="sm" />
                              </span>
                            )}
                          </div>
                          <div className="speed-dial-artist-name">{item.title}</div>
                        </div>
                      );
                    }

                    if (item.kind === "collection") {
                      const ctx = item.ctx;
                      const mixIndex = dailyMixes.findIndex(
                        (mix) => ctx.id === `mix:${mix.id}` || ctx.playlistId === mix.id
                      );
                      const liveMix = dailyMixes[mixIndex];
                      const mixCovers = liveMix
                        ? Array.from(
                            new Set(
                              liveMix.tracks
                                .map((track) => track.thumbnail_url)
                                .filter((url): url is string => Boolean(url))
                            )
                          ).slice(0, 4)
                        : [];
                      const isCtxActive = effectiveContextId === ctx.id;
                      const isCtxPlaying = isCtxActive && effectivePlaying;
                      const isSel = !isCtxActive && selectedDialKey === item.key;
                      const openCtx = (autoPlay: boolean) => {
                        if (ctx.kind === "playlist" && ctx.playlistId) {
                          if (
                            autoPlay &&
                            !playlists.some((playlist) => playlist.id === ctx.playlistId)
                          ) {
                            void onResolveGeneratedMix(ctx.playlistId)
                              .then((mix) => {
                                if (mix?.tracks.length) {
                                  onPlayList(mix.tracks, 0, {
                                    context: {
                                      ...ctx,
                                      id: `mix:${mix.id}`,
                                      kind: "mix",
                                      trackIds: mix.tracks.map((track) => track.id),
                                    },
                                  });
                                } else onNotify("This mix is no longer available");
                              })
                              .catch((error) => onNotify(String(error)));
                          } else if (autoPlay) {
                            api.getPlaylistTracks(ctx.playlistId).then((ts) => {
                              if (ts.length > 0) {
                                onPlayList(ts, 0, {
                                  context: { ...ctx, trackIds: ts.map((tr) => tr.id) },
                                });
                              }
                            });
                          } else {
                            void onOpenLocalPlaylist(ctx.playlistId, {
                              name: ctx.title,
                              cover_url: ctx.cover,
                            });
                          }
                        } else if (ctx.kind === "album" && ctx.browseId) {
                          if (autoPlay) {
                            api
                              .browseYtm(ctx.browseId)
                              .then((p) => {
                                if (p.tracks.length) {
                                  onPlayList(p.tracks, 0, {
                                    context: { ...ctx, trackIds: p.tracks.map((t) => t.id) },
                                  });
                                }
                              })
                              .catch((error) => onNotify(String(error)));
                          } else {
                            void onOpenBrowse(
                              ctx.title,
                              ctx.browseId,
                              null,
                              null,
                              ctx.cover,
                              ctx.subtitle
                            );
                          }
                        } else if (ctx.kind === "radio" && ctx.stationUrl) {
                          void onPlayRadioStation({
                            id: ctx.id,
                            name: ctx.title,
                            country: ctx.subtitle,
                            tags: "",
                            stream_url: ctx.stationUrl,
                            favicon: ctx.cover,
                            bitrate: 128,
                          });
                        } else if (ctx.kind === "mix") {
                          void onResolveGeneratedMix(ctx.id.slice(4))
                            .then((mix) => {
                              if (!mix) {
                                onNotify("This mix is no longer available");
                                return;
                              }
                              if (autoPlay && mix.tracks.length) {
                                onPlayList(mix.tracks, 0, {
                                  context: {
                                    ...ctx,
                                    trackIds: mix.tracks.map((track) => track.id),
                                  },
                                });
                              } else onOpenDailyMix(mix);
                            })
                            .catch((error) => onNotify(String(error)));
                        }
                      };
                      return (
                        <div
                          key={item.key}
                          role="button"
                          tabIndex={0}
                          aria-selected={isSel || isCtxActive}
                          className={`speed-dial-tile${isCtxActive ? " is-playing" : ""}${isSel ? " is-selected" : ""}`}
                          onClick={() => {
                            onSetSelectedDialKey(item.key);
                            openCtx(ctx.kind === "radio");
                          }}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") {
                              e.preventDefault();
                              openCtx(ctx.kind === "radio");
                            }
                          }}
                        >
                          {liveMix ? (
                            <EditorialMixArtwork
                              title={liveMix.title}
                              coverUrl={mixCovers[0]}
                              collageUrls={mixCovers}
                              paletteIndex={mixIndex}
                              className="speed-dial-cover"
                            />
                          ) : (
                            <CoverArt
                              src={ctx.cover}
                              title={ctx.title}
                              className="speed-dial-cover"
                              sizePx={360}
                            />
                          )}
                          <div className="speed-dial-scrim" />
                          {!isCtxActive &&
                            (ctx.kind === "mix" ||
                              Boolean(ctx.browseId?.startsWith("RD")) ||
                              /\bmix\b/i.test(ctx.title) ||
                              Boolean(liveMix)) && <span className="shelf-art-badge">MIX</span>}
                          {!isCtxActive && ctx.kind === "radio" && (
                            <span className="shelf-art-badge is-live">
                              <span className="shelf-live-dot" aria-hidden="true" />
                              <span>LIVE</span>
                            </span>
                          )}
                          {isCtxActive && (
                            <span className="speed-dial-live-pill">
                              <WaveformBars playing={isCtxPlaying} size="sm" />
                            </span>
                          )}
                          <button
                            type="button"
                            className={`speed-dial-play${isCtxActive ? " is-visible" : ""}`}
                            aria-label={isCtxPlaying ? `Pause ${ctx.title}` : `Play ${ctx.title}`}
                            onClick={(e) => {
                              e.stopPropagation();
                              onSetSelectedDialKey(item.key);
                              if (isCtxActive) onTogglePlay();
                              else openCtx(true);
                            }}
                          >
                            {isCtxPlaying ? (
                              <TransportPauseGlyph size={16} />
                            ) : (
                              <TransportPlayGlyph size={16} />
                            )}
                          </button>
                          <div className="speed-dial-caption">
                            <div className="speed-dial-title">{liveMix?.title ?? ctx.title}</div>
                            <div className="speed-dial-sub">
                              {liveMix ? `${liveMix.tracks.length} songs` : ctx.subtitle}
                            </div>
                          </div>
                        </div>
                      );
                    }

                    const t = item.track;
                    const isCurrent = currentSong?.id === t.id;
                    const isNowPlaying = isCurrent && effectivePlaying;
                    const isSel = !isCurrent && selectedDialKey === item.key;
                    return (
                      <div
                        key={item.key}
                        role="button"
                        tabIndex={0}
                        aria-selected={isSel || isCurrent}
                        className={`speed-dial-tile${isCurrent ? " is-playing" : ""}${isSel ? " is-selected" : ""}`}
                        onClick={() => {
                          onSetSelectedDialKey(item.key);
                          void onOpenTrackAlbum(t);
                        }}
                        onContextMenu={(e) => {
                          e.preventDefault();
                          onSetSelectedDialKey(item.key);
                          onOpenTrackMenu(e, t);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            e.preventDefault();
                            void onOpenTrackAlbum(t);
                          }
                        }}
                      >
                        <CoverArt
                          src={t.thumbnail_url}
                          videoId={t.id}
                          fallbackArtist={t.artist}
                          title={t.title}
                          className="speed-dial-cover"
                          sizePx={360}
                        />
                        <div className="speed-dial-scrim" />
                        {isCurrent && (
                          <span className="speed-dial-live-pill">
                            <WaveformBars playing={isNowPlaying} size="sm" />
                          </span>
                        )}
                        <button
                          type="button"
                          className={`speed-dial-play${isCurrent ? " is-visible" : ""}`}
                          aria-label={isNowPlaying ? `Pause ${t.title}` : `Play ${t.title}`}
                          onClick={(e) => {
                            e.stopPropagation();
                            onSetSelectedDialKey(item.key);
                            if (isCurrent) onTogglePlay();
                            else onPlayList(item.list, item.index, { context: null });
                          }}
                        >
                          {isNowPlaying ? (
                            <TransportPauseGlyph size={16} />
                          ) : (
                            <TransportPlayGlyph size={16} />
                          )}
                        </button>
                        <div className="speed-dial-caption">
                          <div className="speed-dial-title">{t.title}</div>
                          <div className="speed-dial-sub">{t.artist}</div>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        </section>
      );
    })()}

    {homeChip === "all" && spotifyMixes.length > 0 && (
      <ShelfSection title="Made for you on Spotify" layout="carousel">
        {sortMixItemsByNumber(spotifyMixes)
          .slice(0, 14)
          .map((mix) => {
            const existing = spotifySyncs.find(
              (s) => s.id === mix.id || s.source_url.includes(mix.id)
            );
            const isMixActive =
              Boolean(existing) &&
              effectiveContextId === `playlist:${existing!.local_playlist_id}`;
            return (
              <ShelfCard
                key={mix.id}
                title={mix.title}
                subtitle={mix.description || "Spotify Mix"}
                coverUrl={mix.cover_url}
                active={isMixActive}
                playing={effectivePlaying}
                sizePx={544}
                onOpen={() => onOpenSpotifyMixOrPlaylist(mix)}
                onContextMenu={(e) => {
                  const link = spotifySyncs.find(
                    (s) => s.id === mix.id || s.source_url.includes(mix.id)
                  );
                  const p = playlists.find((pl) => pl.id === link?.local_playlist_id);
                  if (p) onOpenPlaylistContextMenu(e, p);
                  else onOpenMixFallbackMenu(e, mix);
                }}
                onTogglePlay={onTogglePlay}
              />
            );
          })}
      </ShelfSection>
    )}

    {homeChip === "all" &&
      ytmMixesPage &&
      ytmMixesPage.sections.some((s) => s.items.length > 0) && (
        <ShelfSection title="Mixed for you on YouTube Music" layout="carousel">
          {sortMixItemsByNumber(ytmMixesPage.sections.flatMap((s) => s.items))
            .slice(0, 14)
            .map((item, j) => (
              <ShelfCard
                key={`ytm-mix-${item.playlist_id ?? item.browse_id ?? j}`}
                title={item.title}
                onContextMenu={(e) => onOpenCollectionMenu(e, item)}
                subtitle={item.subtitle}
                coverUrl={item.thumbnail_url}
                videoId={item.video_id}
                fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
                sizePx={480}
                onOpen={() => onOpenShelfItem(item)}
                onPlay={() => onPlayShelfItem(item)}
              />
            ))}
        </ShelfSection>
      )}

    {homeChip === "all" && dailyMixes.length > 0 && (() => {
      const usedCovers = new Set<string>();
      return (
        <ShelfSection title="Daily mixes for you" layout="carousel">
          {dailyMixes.map((mix, mIdx) => {
            const uniqueTrack =
              mix.tracks.find((t) => t.thumbnail_url && !usedCovers.has(t.thumbnail_url)) ??
              mix.tracks[mIdx % Math.max(1, mix.tracks.length)];
            const cover = uniqueTrack?.thumbnail_url ?? null;
            if (cover) usedCovers.add(cover);
            return (
              <ShelfCard
                key={mix.id}
                title={mix.title}
                onContextMenu={(e) => onOpenDailyMixContextMenu(e, mix, cover)}
                subtitle={mix.subtitle}
                coverUrl={cover}
                active={effectiveContextId === `mix:${mix.id}`}
                playing={effectivePlaying}
                collageUrls={Array.from(
                  new Set(
                    mix.tracks
                      .map((t) => t.thumbnail_url)
                      .filter((v): v is string => Boolean(v))
                  )
                ).slice(0, 4)}
                editorialMix={{
                  badge: mix.id.includes("repeat") ? "Heavy Rotation" : "Sonora Mix",
                  paletteIndex: mIdx,
                }}
                fallbackArtist={mix.tracks[0]?.artist}
                sizePx={480}
                onOpen={() => onOpenDailyMix(mix)}
                onPlay={() =>
                  onPlayList(mix.tracks, 0, {
                    context: {
                      id: `mix:${mix.id}`,
                      kind: "mix",
                      title: mix.title,
                      subtitle: mix.subtitle,
                      cover,
                      trackIds: mix.tracks.map((t) => t.id),
                    },
                  })
                }
                onTogglePlay={onTogglePlay}
              />
            );
          })}
        </ShelfSection>
      );
    })()}

    {homeChip === "liked" && (
      <section className="section-block">
        <h2 className="section-heading">Liked songs</h2>
        {likedHeader}
        <div className="track-list">
          {sortedLiked.map((t, idx) => (
            <TrackRow
              key={t.id}
              index={idx}
              track={t}
              active={currentSong?.id === t.id}
              liked={likedIds.has(t.id)}
              downloaded={downloadedIds.has(t.id)}
              downloading={downloadingIds.has(t.id)}
              compact={compactRows}
              showAlbum
              onPlay={() => onPlayList(sortedLiked, idx)}
              onToggleLike={() => onToggleLike(t)}
              onOpenArtist={onOpenArtist}
              onOpenAlbum={onOpenBrowse}
              onDownload={() => onDownload(t)}
              onAddToPlaylist={() => onAddToPlaylist(t)}
              onContextMenu={onOpenTrackMenu}
            />
          ))}
        </div>
      </section>
    )}

    {homeChip === "playlists" &&
      (playlists.length || ytmPlaylistCards.length ? (
        <section className="section-block">
          <h2 className="section-heading">Your playlists</h2>
          <div className="shelf-grid">
            {ytmPlaylistCards}
            {playlists.map((p) => {
              const spMeta = spotifySyncByLocalId.get(p.id);
              return (
                <ShelfCard
                  key={p.id}
                  title={p.name}
                  subtitle={[p.folder_name || spMeta?.folder_name, `${p.track_count} songs`]
                    .filter(Boolean)
                    .join(" · ")}
                  coverUrl={p.cover_url || spMeta?.cover_url}
                  collageUrls={p.collage_urls}
                  active={effectiveContextId === `playlist:${p.id}`}
                  playing={effectivePlaying}
                  sizePx={480}
                  onOpen={() => void onOpenLocalPlaylist(p.id, p)}
                  onContextMenu={(e) => onOpenPlaylistContextMenu(e, p)}
                  onPlay={() =>
                    api.getPlaylistTracks(p.id).then((ts) => {
                      if (ts.length > 0) {
                        onPlayList(ts, 0, {
                          context: {
                            id: `playlist:${p.id}`,
                            kind: "playlist",
                            title: p.name,
                            subtitle: `${ts.length} songs`,
                            cover:
                              p.cover_url || spMeta?.cover_url || ts[0]?.thumbnail_url || null,
                            playlistId: p.id,
                            trackIds: ts.map((t) => t.id),
                          },
                        });
                      }
                    })
                  }
                  onTogglePlay={onTogglePlay}
                />
              );
            })}
          </div>
        </section>
      ) : (
        <EmptyState
          icon={<ListMusic size={30} />}
          title="No playlists yet"
          description="Save or create a playlist from your library."
        />
      ))}

    {homeChip === "all" && tasteTracks.length > 0 && (
      <section className="section-block">
        <div className="metal-section-head">
          <h2 className="section-heading">Picked for your taste</h2>
          <span className="metal-section-rule" />
        </div>
        <div className="quick-grid">
          {tasteTracks.slice(0, 9).map((t, idx) => (
            <TrackRow
              key={`taste-${t.id}`}
              track={t}
              active={currentSong?.id === t.id}
              liked={likedIds.has(t.id)}
              downloaded={downloadedIds.has(t.id)}
              downloading={downloadingIds.has(t.id)}
              compact={compactRows}
              onPlay={() => onPlayList(tasteTracks, idx)}
              onToggleLike={() => onToggleLike(t)}
              onOpenArtist={onOpenArtist}
              onOpenAlbum={onOpenBrowse}
              onDownload={() => onDownload(t)}
              onAddToPlaylist={() => onAddToPlaylist(t)}
              onContextMenu={onOpenTrackMenu}
            />
          ))}
        </div>
      </section>
    )}

    {homeChip === "all" &&
      homePage?.sections.map((sec, i) => (
        <ShelfSection
          key={`${sec.title}-${i}`}
          title={sec.title || "For you"}
          layout="carousel"
        >
          {(/mixed for you|daily mix|song mix/i.test(sec.title || "")
            ? sortMixItemsByNumber(sec.items)
            : sec.items
          ).map((item, j) => {
            const artistCard = isArtistCard(item);
            const secTitle = sec.title || "";
            const isLiveCard =
              /listen together|live/i.test(secTitle) ||
              /\bwatching\b/i.test(item.subtitle || "") ||
              /\bstation\b/i.test(item.title || "");
            const isMixCard =
              /song mix|mixed for you|daily mix/i.test(secTitle) ||
              /^my (super)?mix\b/i.test(item.title || "");
            const artBadge = isLiveCard
              ? { label: "LIVE", live: true }
              : isMixCard
              ? { label: "MIX" }
              : undefined;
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
                artBadge={artBadge}
                sizePx={480}
                onOpen={() => onOpenShelfItem(item)}
                onPlay={() => onPlayShelfItem(item)}
              />
            );
          })}
        </ShelfSection>
      ))}
  </div>
);
