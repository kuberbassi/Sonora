import React from "react";
import { Radio, Shuffle } from "lucide-react";
import { api } from "../../api";
import {
  cleanShelfArtist,
  isArtistCard,
  type PlaybackContextRef,
} from "../../utils/appHelpers";
import { CoverArt, upgradeThumbUrl } from "../CoverArt";
import { ShelfCard } from "../ShelfCard";
import { ShelfSection } from "../ShelfSection";
import { TrackRow } from "../TrackRow";
import { TransportPauseGlyph, TransportPlayGlyph } from "../TransportGlyphs";
import { WarmTooltip } from "../WarmTooltip";
import type { BrowsePage, FollowedArtist, ShelfItem, Track } from "../../types";

export type ArtistViewState = {
  name: string;
  browseId?: string | null;
  heroUrl?: string | null;
  page: BrowsePage | null;
};

type ArtistViewProps = {
  artistView: ArtistViewState;
  ytmSignedIn: boolean;
  followedArtists: FollowedArtist[];
  artistBioExpanded: boolean;
  effectiveContextId: string | null;
  effectivePlaying: boolean;
  effectiveShuffled: boolean;
  currentSong: Track | null;
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  downloadingIds: Set<string>;
  compactRows: boolean;
  onSetArtworkLightbox: (box: { url: string; title: string; subtitle?: string }) => void;
  onSetFollowedArtists: (artists: FollowedArtist[]) => void;
  onSetArtistBioExpanded: React.Dispatch<React.SetStateAction<boolean>>;
  onTogglePlay: () => void;
  onPlayList: (tracks: Track[], index: number, opts?: { context?: PlaybackContextRef }) => void;
  onPlayShuffled: (tracks: Track[], context: PlaybackContextRef) => void;
  onStartRadioFor: (track: Track) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, browseId?: string | null) => void;
  onOpenBrowse: (
    title: string,
    browseId: string,
    params?: string | null,
    playlistId?: string | null,
    initialThumb?: string | null,
    artist?: string | null
  ) => void;
  onDownload: (track: Track) => void;
  onAddToPlaylist: (track: Track) => void;
  onOpenTrackMenu: (e: React.MouseEvent, track: Track) => void;
  onOpenCollectionMenu: (e: React.MouseEvent, item: ShelfItem, artistFallback?: string) => void;
  onOpenShelfItem: (item: ShelfItem, artistFallback?: string) => void;
  onPlayShelfItem: (item: ShelfItem, artistFallback?: string) => void;
  onNotify: (msg: string) => void;
};

export const ArtistView: React.FC<ArtistViewProps> = ({
  artistView,
  ytmSignedIn,
  followedArtists,
  artistBioExpanded,
  effectiveContextId,
  effectivePlaying,
  effectiveShuffled,
  currentSong,
  likedIds,
  downloadedIds,
  downloadingIds,
  compactRows,
  onSetArtworkLightbox,
  onSetFollowedArtists,
  onSetArtistBioExpanded,
  onTogglePlay,
  onPlayList,
  onPlayShuffled,
  onStartRadioFor,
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
  const pfpSrc = artistView.page
    ? artistView.page.thumbnail_url ??
      artistView.heroUrl ??
      artistView.page.tracks[0]?.thumbnail_url ??
      null
    : null;
  const bannerSrc = artistView.heroUrl ?? artistView.page?.thumbnail_url ?? null;
  const discography = (artistView.page?.sections ?? []).filter((section) =>
    /album|single|release/i.test(section.title)
  );
  const relatedShelves = (artistView.page?.sections ?? []).filter(
    (section) => !discography.includes(section) && !/^(top |popular )?songs$/i.test(section.title)
  );
  const releaseYear = (item: ShelfItem) =>
    Number(item.subtitle.match(/\b(?:19|20)\d{2}\b/)?.[0] ?? 0);
  const latestRelease =
    discography
      .flatMap((section) => section.items)
      .filter((item) => item.browse_id)
      .sort((a, b) => releaseYear(b) - releaseYear(a))[0] ?? null;
  const allArtistTracks = artistView.page?.tracks ?? [];
  const artCtxId = `artist:${artistView.browseId ?? artistView.name}`;
  const isArtActive =
    effectiveContextId === artCtxId ||
    Boolean(
      currentSong && currentSong.artist.toLowerCase().includes(artistView.name.toLowerCase())
    );
  const isArtPlaying = isArtActive && effectivePlaying;
  const artCtx: PlaybackContextRef = {
    id: artCtxId,
    kind: "artist",
    title: artistView.name,
    subtitle: artistView.page?.subscriber_count || "Artist",
    cover: pfpSrc,
    browseId: artistView.browseId ?? null,
    artistName: artistView.name,
    trackIds: allArtistTracks.map((tr) => tr.id),
  };

  return (
    <div className="view-enter artist-editorial-page">
      <div className="artist-mobile-hero">
        {bannerSrc && (
          <img
            className="artist-mobile-banner"
            src={upgradeThumbUrl(bannerSrc, 1200) || bannerSrc}
            alt=""
            aria-hidden="true"
          />
        )}
        <div className="artist-mobile-fade" />
        <div className="artist-hero-rings" aria-hidden="true" />
        <div className="artist-mobile-center">
          <div className="artist-kicker-row">
            <span className="artist-verified-kicker">Artist</span>
            {artistView.page?.subscriber_count && (
              <span className="artist-sub-kicker">· {artistView.page.subscriber_count}</span>
            )}
          </div>

          <div className="artist-identity-lockup">
            <button
              type="button"
              className="artist-pfp-btn"
              title="View portrait"
              onClick={() => {
                if (pfpSrc) {
                  onSetArtworkLightbox({
                    url: upgradeThumbUrl(pfpSrc, 1200) || pfpSrc,
                    title: artistView.name,
                    subtitle: artistView.page?.subscriber_count ?? "Artist",
                  });
                }
              }}
            >
              <CoverArt
                src={pfpSrc}
                title={artistView.name}
                className="artist-center-pfp"
                round
                artistFallback
                sizePx={640}
              />
            </button>
            <div className="artist-title-stack">
              <h1 className="artist-center-name">{artistView.name}</h1>
            </div>
          </div>

          {allArtistTracks.length > 0 && (
            <div className="artist-hero-bubbles">
              <button
                type="button"
                className="hero-play-orb"
                title={isArtPlaying ? "Pause artist" : "Play top songs"}
                aria-label={isArtPlaying ? "Pause artist" : "Play top songs"}
                onClick={() => {
                  if (isArtActive) onTogglePlay();
                  else onPlayList(allArtistTracks, 0, { context: artCtx });
                }}
              >
                {isArtPlaying ? (
                  <TransportPauseGlyph size={22} />
                ) : (
                  <TransportPlayGlyph size={22} />
                )}
              </button>
              <WarmTooltip label="Shuffle artist">
                <button
                  type="button"
                  className={`hero-action-orb${effectiveShuffled && isArtActive ? " is-active" : ""}`}
                  aria-pressed={effectiveShuffled && isArtActive}
                  aria-label="Shuffle artist"
                  onClick={() => onPlayShuffled(allArtistTracks, artCtx)}
                >
                  <Shuffle size={17} />
                </button>
              </WarmTooltip>
              <WarmTooltip label="Artist radio">
                <button
                  type="button"
                  className="hero-action-orb"
                  aria-label="Artist radio"
                  onClick={() => onStartRadioFor(allArtistTracks[0])}
                >
                  <Radio size={17} />
                </button>
              </WarmTooltip>
              {artistView.browseId && (
                <button
                  type="button"
                  className={`artist-subscribe-pill${followedArtists.some((a) => a.browse_id === artistView.browseId) ? " is-subscribed" : ""}`}
                  aria-pressed={followedArtists.some((a) => a.browse_id === artistView.browseId)}
                  onClick={async () => {
                    const id = artistView.browseId!;
                    const following = followedArtists.some((a) => a.browse_id === id);
                    try {
                      const known =
                        artistView.page?.sections
                          .filter((sec) => /album|single|release/i.test(sec.title))
                          .flatMap((sec) =>
                            sec.items.map((i) => i.browse_id).filter((v): v is string => Boolean(v))
                          ) ?? [];
                      onSetFollowedArtists(
                        following
                          ? await api.unfollowArtist(id)
                          : await api.followArtist(id, artistView.name, pfpSrc, known)
                      );
                      if (ytmSignedIn) {
                        api.toggleSubscribeArtist(artistView.page?.channel_id ?? id, !following).catch(() => {});
                      }
                      onNotify(
                        following ? `Unfollowed ${artistView.name}` : `Following ${artistView.name}`
                      );
                    } catch (error) {
                      onNotify(String(error));
                    }
                  }}
                >
                  {followedArtists.some((a) => a.browse_id === artistView.browseId)
                    ? "Following"
                    : "Follow"}
                </button>
              )}
            </div>
          )}
        </div>
      </div>

      {(allArtistTracks.length > 0 || (latestRelease && latestRelease.browse_id)) && (
        <section className="section-block artist-primary-grid">
          {allArtistTracks.length > 0 && (
            <div className="artist-popular-col">
              <div className="metal-section-head">
                <h2 className="section-heading">Popular</h2>
                <span className="metal-section-rule" />
              </div>
              <div className="track-list">
                {allArtistTracks.slice(0, 6).map((t, idx) => (
                  <TrackRow
                    key={`${t.id}-${idx}`}
                    index={idx}
                    track={t}
                    active={currentSong?.id === t.id}
                    liked={likedIds.has(t.id)}
                    downloaded={downloadedIds.has(t.id)}
                    downloading={downloadingIds.has(t.id)}
                    compact={compactRows}
                    playCount={artistView.page?.track_play_counts?.[t.id] ?? null}
                    onPlay={() => onPlayList(allArtistTracks, idx, { context: artCtx })}
                    onToggleLike={() => onToggleLike(t)}
                    onOpenArtist={onOpenArtist}
                    onOpenAlbum={onOpenBrowse}
                    onDownload={() => onDownload(t)}
                    onAddToPlaylist={() => onAddToPlaylist(t)}
                    onContextMenu={onOpenTrackMenu}
                  />
                ))}
              </div>
            </div>
          )}

          {latestRelease && latestRelease.browse_id && (
            <div className="artist-spotlight-col">
              <div className="metal-section-head">
                <h2 className="section-heading">Latest release</h2>
                <span className="metal-section-rule" />
              </div>
              <div
                role="button"
                tabIndex={0}
                className="artist-spotlight-card"
                onClick={() =>
                  onOpenBrowse(
                    latestRelease.title,
                    latestRelease.browse_id!,
                    latestRelease.params,
                    latestRelease.playlist_id,
                    latestRelease.thumbnail_url,
                    cleanShelfArtist(latestRelease.subtitle)
                  )
                }
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    onOpenBrowse(
                      latestRelease.title,
                      latestRelease.browse_id!,
                      latestRelease.params,
                      latestRelease.playlist_id,
                      latestRelease.thumbnail_url,
                      cleanShelfArtist(latestRelease.subtitle)
                    );
                  }
                }}
              >
                <CoverArt
                  src={latestRelease.thumbnail_url}
                  fallbackArtist={artistView.name}
                  title={latestRelease.title}
                  className="artist-spotlight-art"
                  sizePx={480}
                />
                <div className="artist-spotlight-body">
                  <span className="artist-spotlight-kicker">
                    {latestRelease.subtitle || "Featured Release"}
                  </span>
                  <div className="artist-spotlight-title">{latestRelease.title}</div>
                  <div className="artist-spotlight-cta">
                    <span>Open release</span>
                  </div>
                </div>
              </div>
            </div>
          )}
        </section>
      )}

      {[...discography, ...relatedShelves].map((sec, i) => (
        <ShelfSection key={`${sec.title}-${i}`} title={sec.title || "Discography"} layout="carousel">
          {(discography.includes(sec)
            ? [...sec.items].sort((a, b) => releaseYear(b) - releaseYear(a))
            : sec.items
          ).map((item, j) => {
            const isArtistItem = isArtistCard(item);
            return (
              <ShelfCard
                key={`${item.title}-${j}`}
                title={item.title}
                onContextMenu={(e) => onOpenCollectionMenu(e, item, artistView.name)}
                subtitle={item.subtitle}
                coverUrl={item.thumbnail_url}
                videoId={item.video_id}
                fallbackArtist={artistView.name}
                round={isArtistItem}
                artistFallback={isArtistItem}
                sizePx={480}
                onOpen={() => openShelf(item)}
                onPlay={() => onPlayShelfItem(item, artistView.name)}
              />
            );
          })}
        </ShelfSection>
      ))}

      {artistView.page?.subtitle && (
        <section className="section-block">
          <div className="metal-section-head">
            <h2 className="section-heading">About {artistView.name}</h2>
            <span className="metal-section-rule" />
          </div>
          <div className="artist-bio-panel">
            <div className="artist-bio-heading">
              <CoverArt
                src={pfpSrc}
                title={artistView.name}
                round
                artistFallback
                className="artist-bio-portrait"
              />
              {artistView.name}
            </div>
            <p
              className={`artist-bio-copy${!artistBioExpanded && artistView.page.subtitle.length > 320 ? " is-clamped" : ""}`}
            >
              {artistView.page.subtitle}
            </p>
            {artistView.page.subtitle.length > 320 && (
              <button
                type="button"
                className="pill-btn"
                aria-expanded={artistBioExpanded}
                onClick={() => onSetArtistBioExpanded((v) => !v)}
              >
                {artistBioExpanded ? "Show less" : "Read more"}
              </button>
            )}
          </div>
        </section>
      )}
    </div>
  );

  function openShelf(item: ShelfItem) {
    onOpenShelfItem(item, artistView.name);
  }
};
