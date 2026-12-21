import React, { useEffect, useState } from "react";
import {
  ChevronLeft,
  ChevronRight,
  Clock,
  Disc3,
  Download,
  FolderPlus,
  HardDrive,
  Layers,
  Play,
  Radio as RadioIcon,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { api } from "../api";
import type {
  BrowsePage,
  DownloadedTrack,
  LocalLibraryBundle,
  MoodGenreItem,
  RadioStation,
  ReplayStats,
  SearchBundle,
  ShelfItem,
  Track,
} from "../types";
import { CoverArt, upgradeThumbUrl } from "./CoverArt";
import { RubberSegment } from "./RubberSegment";
import { ShelfCard } from "./ShelfCard";
import { ShelfSection } from "./ShelfSection";
import { TrackRow } from "./TrackRow";
import { TransportPlayGlyph, WaveformBars } from "./TransportGlyphs";

export const RadioView: React.FC<{
  stations: RadioStation[];
  loading: boolean;
  activeStationUrl: string | null;
  onSearch: (q: string) => void;
  onPlayStation: (s: RadioStation) => void;
}> = ({ stations, loading, activeStationUrl, onSearch, onPlayStation }) => {
  const [query, setQuery] = useState("");

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Live radio</h1>
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          onSearch(query);
        }}
        className="inline-form"
      >
        <input
          className="field-input"
          placeholder="Search stations, genres, or cities"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button type="submit" className="pill-btn primary" disabled={loading}>
          <Search size={14} />
          <span>{loading ? "Loading" : "Find stations"}</span>
        </button>
      </form>

      <div className="station-grid">
        {stations.map((s) => {
          const active = activeStationUrl === s.stream_url;
          return (
            <button
              key={s.id}
              type="button"
              className={`station-card${active ? " active" : ""}`}
              onClick={() => onPlayStation(s)}
            >
              <div className="station-art-wrap">
                {s.favicon ? (
                  <img className="station-art" src={s.favicon} alt="" />
                ) : (
                  <div className="station-art placeholder">
                    <RadioIcon size={22} />
                  </div>
                )}
              </div>
              <div className="station-meta">
                <div className="shelf-title">{s.name}</div>
                <div className="shelf-sub">
                  {[s.country, s.bitrate ? `${s.bitrate} kbps` : null].filter(Boolean).join(" · ")}
                </div>
              </div>
              <span className="station-play-badge">
                {active ? <WaveformBars playing size="sm" /> : <TransportPlayGlyph size={14} />}
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
};

function formatHourLabel(hr: number): string {
  const h = ((hr % 24) + 24) % 24;
  if (h === 0) return "12 AM";
  if (h === 12) return "12 PM";
  return h < 12 ? `${h} AM` : `${h - 12} PM`;
}

function describeListeningPersona(hourBuckets: number[]): {
  peakHour: number;
  peakLabel: string;
  archetype: string;
  subtitle: string;
} {
  const buckets = hourBuckets.length === 24 ? hourBuckets : new Array(24).fill(0);
  let peakHour = 21;
  let peakVal = -1;
  for (let i = 0; i < 24; i++) {
    if (buckets[i] > peakVal) {
      peakVal = buckets[i];
      peakHour = i;
    }
  }
  const peakLabel = formatHourLabel(peakHour);
  if (peakHour >= 22 || peakHour < 4) {
    return {
      peakHour,
      peakLabel,
      archetype: "After-Hours Audiophile",
      subtitle: `Peak rotation strikes around ${peakLabel}, when everything else goes quiet.`,
    };
  }
  if (peakHour >= 4 && peakHour < 11) {
    return {
      peakHour,
      peakLabel,
      archetype: "Sunrise Curator",
      subtitle: `Your heaviest listening starts early, peaking around ${peakLabel}.`,
    };
  }
  if (peakHour >= 11 && peakHour < 17) {
    return {
      peakHour,
      peakLabel,
      archetype: "Midday Engine",
      subtitle: `Music anchors your afternoon flow with peak plays at ${peakLabel}.`,
    };
  }
  return {
    peakHour,
    peakLabel,
    archetype: "Golden Hour Regular",
    subtitle: `Evening winds down to your favorite queue around ${peakLabel}.`,
  };
}

function exportWrappedPosterPng(stats: ReplayStats, daysLabel: string, archetype: string) {
  const canvas = document.createElement("canvas");
  canvas.width = 1080;
  canvas.height = 1350;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const grad = ctx.createLinearGradient(0, 0, 1080, 1350);
  grad.addColorStop(0, "#101420");
  grad.addColorStop(0.55, "#191529");
  grad.addColorStop(1, "#0d0e13");
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, 1080, 1350);

  const glow = ctx.createRadialGradient(840, 240, 20, 840, 240, 560);
  glow.addColorStop(0, "rgba(128, 148, 255, 0.34)");
  glow.addColorStop(1, "rgba(128, 148, 255, 0)");
  ctx.fillStyle = glow;
  ctx.fillRect(0, 0, 1080, 1350);

  ctx.strokeStyle = "rgba(255,255,255,0.14)";
  ctx.lineWidth = 2;
  ctx.strokeRect(48, 48, 984, 1254);

  ctx.fillStyle = "rgba(255,255,255,0.68)";
  ctx.font = "600 24px system-ui, -apple-system, sans-serif";
  ctx.fillText(`SONORA WRAPPED  ·  ${daysLabel.toUpperCase()}`, 88, 122);

  ctx.fillStyle = "#ffffff";
  ctx.font = "700 66px system-ui, -apple-system, sans-serif";
  const leadArtist = stats.top_artists[0]?.artist ?? "Your Rotation";
  ctx.fillText(leadArtist.slice(0, 24), 88, 206);

  ctx.fillStyle = "#b7c4ff";
  ctx.font = "600 30px system-ui, -apple-system, sans-serif";
  ctx.fillText(archetype, 88, 260);

  const mins = Math.round(stats.total_heard_ms / 60_000);
  const hours = (mins / 60).toFixed(1);
  const statPairs: [string, string][] = [
    ["STREAMS", `${stats.total_plays}`],
    ["HOURS", `${hours}h`],
    ["ARTISTS", `${stats.unique_artists || stats.top_artists.length}`],
    ["STREAK", `${stats.longest_streak_days || 1}d`],
  ];
  statPairs.forEach(([k, v], i) => {
    const x = 88 + i * 230;
    ctx.fillStyle = "rgba(255,255,255,0.06)";
    ctx.fillRect(x, 315, 206, 136);
    ctx.fillStyle = "rgba(255,255,255,0.55)";
    ctx.font = "600 18px system-ui, sans-serif";
    ctx.fillText(k, x + 22, 356);
    ctx.fillStyle = "#ffffff";
    ctx.font = "700 44px system-ui, sans-serif";
    ctx.fillText(v, x + 22, 418);
  });

  ctx.fillStyle = "rgba(255,255,255,0.6)";
  ctx.font = "600 22px system-ui, sans-serif";
  ctx.fillText("TOP TRACKS", 88, 535);
  stats.top_tracks.slice(0, 5).forEach((entry, i) => {
    const y = 602 + i * 108;
    ctx.fillStyle = i === 0 ? "#b7c4ff" : "rgba(255,255,255,0.45)";
    ctx.font = "700 32px system-ui, sans-serif";
    ctx.fillText(`0${i + 1}`, 88, y);
    ctx.fillStyle = "#ffffff";
    ctx.font = "600 31px system-ui, sans-serif";
    ctx.fillText(entry.track.title.slice(0, 32), 160, y);
    ctx.fillStyle = "rgba(255,255,255,0.62)";
    ctx.font = "400 22px system-ui, sans-serif";
    ctx.fillText(`${entry.track.artist.slice(0, 34)}  ·  ${entry.play_count} plays`, 160, y + 34);
  });

  ctx.fillStyle = "rgba(255,255,255,0.45)";
  ctx.font = "500 22px system-ui, sans-serif";
  ctx.fillText("sonora.kuberbassi.com", 88, 1255);

  const link = document.createElement("a");
  link.download = `sonora-wrapped-${daysLabel.toLowerCase().replace(/\s+/g, "-")}.png`;
  link.href = canvas.toDataURL("image/png");
  link.click();
}

export const ReplayView: React.FC<{
  stats: ReplayStats | null;
  days: number;
  likedIds: Set<string>;
  currentSongId: string | null;
  compact: boolean;
  onChangeDays: (d: number) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
}> = ({
  stats,
  days,
  likedIds,
  currentSongId,
  compact,
  onChangeDays,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onContextMenu,
}) => {
  const [storyOpen, setStoryOpen] = useState(false);
  const [slideIdx, setSlideIdx] = useState(0);

  const totalMinutes = stats ? Math.round(stats.total_heard_ms / 60_000) : 0;
  const totalHours = (totalMinutes / 60).toFixed(1);
  const tracksOnly = stats?.top_tracks.map((x) => x.track) ?? [];
  const topTrack = stats?.top_tracks[0] ?? null;
  const topArtist = stats?.top_artists[0] ?? null;
  const hourBuckets = stats?.hour_buckets?.length === 24 ? stats.hour_buckets : new Array(24).fill(0);
  const maxHour = Math.max(1, ...hourBuckets);
  const persona = describeListeningPersona(hourBuckets);
  const daysLabel = days === 7 ? "7 days" : days === 30 ? "30 days" : days === 365 ? "Year" : "All time";
  const maxTrackPlays = Math.max(1, ...(stats?.top_tracks.slice(0, 5).map((t) => t.play_count) ?? [1]));
  const heroArt = upgradeThumbUrl(
    topArtist?.thumbnail_url ?? tracksOnly[0]?.thumbnail_url,
    720
  );
  const storySlidesCount = 5;

  useEffect(() => {
    if (!storyOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setStoryOpen(false);
      else if (e.key === "ArrowRight" || e.key === " ") {
        e.preventDefault();
        setSlideIdx((i) => Math.min(storySlidesCount - 1, i + 1));
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        setSlideIdx((i) => Math.max(0, i - 1));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [storyOpen]);

  return (
    <div className="view-enter">
      <div className="hero-header">
        <h1 className="hero-title">Sonora Wrapped</h1>
        <RubberSegment
          size="sm"
          equalSlots={false}
          aria-label="Wrapped period"
          value={String(days)}
          onChange={(d) => onChangeDays(Number(d))}
          items={[
            { value: "7", label: "7 days" },
            { value: "30", label: "30 days" },
            { value: "365", label: "Year" },
            { value: "0", label: "All time" },
          ]}
        />
      </div>

      {/* Wrapped Spotlight Hero Card */}
      <div className="wrapped-hero">
        {heroArt && <img className="wrapped-hero-blur" src={heroArt} alt="" aria-hidden="true" />}
        <div className="wrapped-hero-scrim" />
        <div className="wrapped-hero-inner">
          <div className="wrapped-spotlight-left">
            <span className="detail-kind">Listening signature · {persona.archetype}</span>
            <h2 className="wrapped-headline">
              {topArtist ? `${topArtist.artist} leads your rotation` : "Start playing to build your Wrapped"}
            </h2>
            <p className="settings-desc" style={{ maxWidth: 480 }}>
              {stats && stats.total_plays > 0
                ? `${stats.total_plays} streams across ${stats.unique_tracks} unique songs (${totalHours} hours tuned in). ${persona.subtitle}`
                : "Play tracks and sync your YouTube Music history to unlock your full listening story."}
            </p>
            {stats && stats.total_plays > 0 && (
              <div style={{ display: "flex", gap: 10, flexWrap: "wrap", marginTop: 14 }}>
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={() => {
                    setSlideIdx(0);
                    setStoryOpen(true);
                  }}
                >
                  <Layers size={14} />
                  <span>Play Wrapped story</span>
                </button>
                {tracksOnly.length > 0 && (
                  <button
                    type="button"
                    className="pill-btn"
                    onClick={() => onPlayList(tracksOnly, 0)}
                  >
                    <Play size={14} fill="currentColor" />
                    <span>Play mix</span>
                  </button>
                )}
                <button
                  type="button"
                  className="pill-btn"
                  onClick={() => exportWrappedPosterPng(stats, daysLabel, persona.archetype)}
                >
                  <Download size={14} />
                  <span>Save poster</span>
                </button>
              </div>
            )}
          </div>

          {topArtist && (
            <button
              type="button"
              className="wrapped-artist-pill"
              onClick={() => onOpenArtist(topArtist.artist, topArtist.artist_id)}
            >
              <CoverArt
                src={topArtist.thumbnail_url ?? tracksOnly[0]?.thumbnail_url}
                title={topArtist.artist}
                className="wrapped-artist-avatar"
                round
                artistFallback
                sizePx={320}
              />
              <div style={{ textAlign: "left" }}>
                <div className="detail-kind">#1 Top Artist</div>
                <div className="shelf-title" style={{ fontSize: 16 }}>
                  {topArtist.artist}
                </div>
                <div className="shelf-sub">{topArtist.play_count} plays</div>
              </div>
            </button>
          )}
        </div>
      </div>

      <div className="stat-grid stat-grid-4">
        <div className="stat-card">
          <div className="stat-label">Total streams</div>
          <div className="stat-value">{stats?.total_plays ?? 0}</div>
        </div>
        <div className="stat-card">
          <div className="stat-label">Minutes tuned in</div>
          <div className="stat-value">{totalMinutes}</div>
        </div>
        <div className="stat-card">
          <div className="stat-label">Unique songs &amp; artists</div>
          <div className="stat-value">
            {stats?.unique_tracks ?? 0}
            <span className="stat-sub-inline"> / {stats?.unique_artists ?? stats?.top_artists.length ?? 0} artists</span>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-label">Best streak</div>
          <div className="stat-value">
            {stats?.longest_streak_days ?? 0}d
            <span className="stat-sub-inline"> · {stats?.active_days ?? 0} active days</span>
          </div>
        </div>
      </div>

      {stats && stats.total_plays > 0 && (
        <section className="section-block">
          <div className="wrapped-clock-card">
            <div className="wrapped-clock-head">
              <div>
                <h2 className="section-heading" style={{ marginBottom: 2 }}>Listening rhythm</h2>
                <p className="settings-desc">
                  Peak activity around {persona.peakLabel} ({persona.archetype})
                </p>
              </div>
              <span className="quality-pill">
                <Clock size={12} />
                <span>{persona.peakLabel} peak</span>
              </span>
            </div>
            <div className="wrapped-clock-bars" aria-label="Hourly listening distribution">
              {hourBuckets.map((count, hr) => {
                const hPct = count > 0 ? Math.max(12, Math.round((count / maxHour) * 100)) : 4;
                const peak = hr === persona.peakHour && count > 0;
                return (
                  <div
                    key={hr}
                    className={`wrapped-clock-col${peak ? " peak" : ""}`}
                    title={`${formatHourLabel(hr)}: ${count} plays`}
                  >
                    <div className="wrapped-clock-fill" style={{ height: `${hPct}%` }} />
                    {hr % 6 === 0 && <span className="wrapped-clock-tick">{formatHourLabel(hr)}</span>}
                  </div>
                );
              })}
            </div>
          </div>
        </section>
      )}

      {stats && stats.top_tracks.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Top 5 podium</h2>
          <div className="wrapped-podium">
            {stats.top_tracks.slice(0, 5).map((entry, idx) => {
              const pct = Math.max(12, Math.round((entry.play_count / maxTrackPlays) * 100));
              return (
                <button
                  key={`${entry.track.id}-podium-${idx}`}
                  type="button"
                  className="podium-row"
                  onClick={() => onPlayList(tracksOnly, idx)}
                >
                  <span className="podium-rank">{idx + 1}</span>
                  <CoverArt
                    src={entry.track.thumbnail_url}
                    title={entry.track.title}
                    className="track-art"
                    sizePx={180}
                  />
                  <div className="podium-meta">
                    <div className="podium-top">
                      <span className="track-title">{entry.track.title}</span>
                      <span className="track-dur">{entry.play_count} plays</span>
                    </div>
                    <div className="podium-bar-track">
                      <div className="podium-bar-fill" style={{ width: `${pct}%` }} />
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </section>
      )}

      {stats && stats.top_artists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Top artists</h2>
          <div className="shelf-grid">
            {stats.top_artists.map((a) => (
              <ShelfCard
                key={a.artist}
                title={a.artist}
                subtitle={`${a.play_count} plays`}
                coverUrl={a.thumbnail_url}
                round
                artistFallback
                sizePx={360}
                onOpen={() => onOpenArtist(a.artist, a.artist_id)}
              />
            ))}
          </div>
        </section>
      )}

      {stats && stats.top_albums && stats.top_albums.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Top albums</h2>
          <div className="shelf-grid">
            {stats.top_albums.map((alb) => (
              <ShelfCard
                key={`${alb.album_id ?? alb.title}-${alb.artist}`}
                title={alb.title}
                subtitle={`${alb.artist} · ${alb.play_count} plays`}
                coverUrl={alb.thumbnail_url}
                sizePx={360}
                onOpen={() => {
                  if (alb.album_id && onOpenAlbum) onOpenAlbum(alb.title, alb.album_id);
                  else onOpenArtist(alb.artist);
                }}
              />
            ))}
          </div>
        </section>
      )}

      {stats && stats.top_tracks.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Most played songs</h2>
          <div className="track-list">
            {stats.top_tracks.map((entry, idx) => (
              <TrackRow
                key={entry.track.id}
                index={idx}
                track={entry.track}
                active={currentSongId === entry.track.id}
                liked={likedIds.has(entry.track.id)}
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(tracksOnly, idx)}
                onToggleLike={() => onToggleLike(entry.track)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenAlbum}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}

      {storyOpen && stats && (
        <div
          className="wrapped-story-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label="Sonora Wrapped story"
          onClick={() => setStoryOpen(false)}
        >
          <div className="wrapped-story-card" onClick={(e) => e.stopPropagation()}>
            {heroArt && <img className="wrapped-hero-blur" src={heroArt} alt="" aria-hidden="true" />}
            <div className="wrapped-story-scrim" />

            <div className="wrapped-story-top">
              <div className="wrapped-story-progress">
                {Array.from({ length: storySlidesCount }, (_, i) => (
                  <button
                    key={i}
                    type="button"
                    className={`wrapped-story-bar${i <= slideIdx ? " active" : ""}`}
                    aria-label={`Slide ${i + 1}`}
                    onClick={() => setSlideIdx(i)}
                  />
                ))}
              </div>
              <button
                type="button"
                className="detail-circle-btn"
                aria-label="Close Wrapped story"
                onClick={() => setStoryOpen(false)}
              >
                <X size={16} />
              </button>
            </div>

            <div className="wrapped-story-body">
              {slideIdx === 0 && (
                <div className="wrapped-story-slide">
                  <span className="detail-kind">Sonora Wrapped · {daysLabel}</span>
                  <h2 className="wrapped-story-title">{stats.total_plays} streams that shaped your rotation</h2>
                  <p className="wrapped-story-sub">
                    {totalHours} hours across {stats.unique_tracks} tracks and {stats.active_days} active days.
                  </p>
                  <div className="wrapped-story-metrics">
                    <div>
                      <strong>{totalMinutes}</strong>
                      <span>Minutes</span>
                    </div>
                    <div>
                      <strong>{stats.longest_streak_days}d</strong>
                      <span>Longest streak</span>
                    </div>
                    <div>
                      <strong>{stats.unique_artists || stats.top_artists.length}</strong>
                      <span>Artists</span>
                    </div>
                  </div>
                </div>
              )}

              {slideIdx === 1 && (
                <div className="wrapped-story-slide">
                  <span className="detail-kind">Sound signature</span>
                  <h2 className="wrapped-story-title">{persona.archetype}</h2>
                  <p className="wrapped-story-sub">{persona.subtitle}</p>
                  <div className="wrapped-clock-bars story">
                    {hourBuckets.map((c, hr) => (
                      <div
                        key={hr}
                        className={`wrapped-clock-col${hr === persona.peakHour && c > 0 ? " peak" : ""}`}
                      >
                        <div
                          className="wrapped-clock-fill"
                          style={{ height: `${c > 0 ? Math.max(14, Math.round((c / maxHour) * 100)) : 4}%` }}
                        />
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {slideIdx === 2 && topTrack && (
                <div className="wrapped-story-slide">
                  <span className="detail-kind">#1 Anthem · {topTrack.play_count} plays</span>
                  <CoverArt
                    src={topTrack.track.thumbnail_url}
                    title={topTrack.track.title}
                    className="wrapped-story-art"
                    sizePx={544}
                  />
                  <h2 className="wrapped-story-title">{topTrack.track.title}</h2>
                  <p className="wrapped-story-sub">
                    {topTrack.track.artist} · {Math.max(1, Math.round(topTrack.total_heard_ms / 60_000))} min listened
                  </p>
                  <button
                    type="button"
                    className="pill-btn primary"
                    onClick={() => onPlayList(tracksOnly, 0)}
                  >
                    <Play size={14} fill="currentColor" />
                    <span>Play #1 anthem</span>
                  </button>
                </div>
              )}

              {slideIdx === 3 && (
                <div className="wrapped-story-slide">
                  <span className="detail-kind">Your top artist</span>
                  {topArtist && (
                    <CoverArt
                      src={topArtist.thumbnail_url ?? tracksOnly[0]?.thumbnail_url}
                      title={topArtist.artist}
                      className="wrapped-story-art round"
                      round
                      artistFallback
                      sizePx={420}
                    />
                  )}
                  <h2 className="wrapped-story-title">{topArtist?.artist ?? "Your Favorites"}</h2>
                  <div className="wrapped-story-list">
                    {stats.top_artists.slice(0, 4).map((a, i) => (
                      <div key={a.artist} className="wrapped-story-line">
                        <span>0{i + 1}</span>
                        <strong>{a.artist}</strong>
                        <em>{a.play_count}</em>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {slideIdx === 4 && (
                <div className="wrapped-story-slide">
                  <span className="detail-kind">Summary · {daysLabel}</span>
                  <h2 className="wrapped-story-title">Keep your Wrapped poster</h2>
                  <div className="wrapped-story-list">
                    {stats.top_tracks.slice(0, 5).map((entry, i) => (
                      <div key={entry.track.id} className="wrapped-story-line">
                        <span>0{i + 1}</span>
                        <strong>{entry.track.title}</strong>
                        <em>{entry.play_count}</em>
                      </div>
                    ))}
                  </div>
                  <div style={{ display: "flex", gap: 10, justifyContent: "center", flexWrap: "wrap", marginTop: 12 }}>
                    <button
                      type="button"
                      className="pill-btn primary"
                      onClick={() => exportWrappedPosterPng(stats, daysLabel, persona.archetype)}
                    >
                      <Download size={14} />
                      <span>Download poster PNG</span>
                    </button>
                    {tracksOnly.length > 0 && (
                      <button
                        type="button"
                        className="pill-btn"
                        onClick={() => onPlayList(tracksOnly, 0)}
                      >
                        <Play size={14} fill="currentColor" />
                        <span>Play Wrapped mix</span>
                      </button>
                    )}
                  </div>
                </div>
              )}
            </div>

            <div className="wrapped-story-nav">
              <button
                type="button"
                className="pill-btn"
                disabled={slideIdx === 0}
                onClick={() => setSlideIdx((i) => Math.max(0, i - 1))}
              >
                <ChevronLeft size={14} />
                <span>Previous</span>
              </button>
              <span className="settings-desc">
                {slideIdx + 1} / {storySlidesCount}
              </span>
              {slideIdx < storySlidesCount - 1 ? (
                <button
                  type="button"
                  className="pill-btn primary"
                  onClick={() => setSlideIdx((i) => Math.min(storySlidesCount - 1, i + 1))}
                >
                  <span>Next</span>
                  <ChevronRight size={14} />
                </button>
              ) : (
                <button type="button" className="pill-btn primary" onClick={() => setStoryOpen(false)}>
                  <span>Done</span>
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

export const DownloadsView: React.FC<{
  downloads: DownloadedTrack[];
  localLibrary: LocalLibraryBundle;
  likedIds: Set<string>;
  currentSongId: string | null;
  compact: boolean;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onRemoved: (updated: DownloadedTrack[]) => void;
  onLocalUpdated: (updated: LocalLibraryBundle) => void;
  onNotify: (msg: string) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track, onRemove?: () => void) => void;
}> = ({
  downloads,
  localLibrary,
  likedIds,
  currentSongId,
  compact,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onRemoved,
  onLocalUpdated,
  onNotify,
  onContextMenu,
}) => {
  const [section, setSection] = useState<"downloads" | "local">(
    downloads.length === 0 && localLibrary.tracks.length > 0 ? "local" : "downloads"
  );
  const [scanning, setScanning] = useState(false);

  const dlTracks = downloads.map((d) => d.track);
  const dlMb = downloads.reduce((acc, d) => acc + d.size_bytes, 0) / (1024 * 1024);
  const localTracks = localLibrary.tracks.map((t) => t.track);
  const localMb = localLibrary.tracks.reduce((acc, t) => acc + t.size_bytes, 0) / (1024 * 1024);
  const activeTracks = section === "downloads" ? dlTracks : localTracks;

  const handleAddFolder = async () => {
    try {
      const picked = await api.pickLocalFolder();
      if (!picked) return;
      setScanning(true);
      const bundle = await api.addLocalFolder(picked);
      onLocalUpdated(bundle);
      setSection("local");
      onNotify(`Scanned ${bundle.tracks.length} local tracks`);
    } catch (e) {
      onNotify(String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleRescan = async () => {
    setScanning(true);
    try {
      const bundle = await api.scanLocalFolders();
      onLocalUpdated(bundle);
      onNotify(`Scanned ${bundle.tracks.length} local tracks`);
    } catch (e) {
      onNotify(String(e));
    } finally {
      setScanning(false);
    }
  };

  return (
    <div className="view-enter">
      <div className="hero-header">
        <div>
          <h1 className="hero-title">Offline &amp; Local</h1>
          <p className="settings-desc" style={{ marginTop: 4 }}>
            {section === "downloads"
              ? `${downloads.length} offline downloads · ${dlMb.toFixed(1)} MB stored`
              : `${localLibrary.tracks.length} local library tracks across ${localLibrary.folders.length} folders · ${(localMb / 1024 >= 1 ? `${(localMb / 1024).toFixed(2)} GB` : `${localMb.toFixed(1)} MB`)}`}
          </p>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
          <RubberSegment<"downloads" | "local">
            size="sm"
            aria-label="Offline source"
            value={section}
            onChange={setSection}
            items={[
              { value: "downloads", label: `Downloads (${downloads.length})` },
              { value: "local", label: `Local folders (${localLibrary.tracks.length})` },
            ]}
          />
          {section === "local" && (
            <>
              <button
                type="button"
                className="pill-btn"
                disabled={scanning}
                onClick={handleAddFolder}
              >
                <FolderPlus size={14} />
                <span>{scanning ? "Scanning" : "Add folder"}</span>
              </button>
              {localLibrary.folders.length > 0 && (
                <button
                  type="button"
                  className="detail-circle-btn"
                  title="Rescan local folders"
                  aria-label="Rescan local folders"
                  disabled={scanning}
                  onClick={handleRescan}
                >
                  <RefreshCw size={14} className={scanning ? "spin" : undefined} />
                </button>
              )}
            </>
          )}
          {activeTracks.length > 0 && (
            <button
              type="button"
              className="pill-btn primary"
              onClick={() => onPlayList(activeTracks, 0)}
            >
              <Play size={14} fill="currentColor" />
              <span>Play all</span>
            </button>
          )}
        </div>
      </div>

      {section === "downloads" ? (
        downloads.length === 0 ? (
          <div className="empty-state">
            <Disc3 size={22} />
            <p>Downloaded songs play offline even without internet.</p>
          </div>
        ) : (
          <div className="track-list">
            {downloads.map((d, idx) => (
              <TrackRow
                key={d.track.id}
                index={idx}
                track={d.track}
                active={currentSongId === d.track.id}
                liked={likedIds.has(d.track.id)}
                downloaded
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(dlTracks, idx)}
                onToggleLike={() => onToggleLike(d.track)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={onOpenAlbum}
                onContextMenu={onContextMenu}
                onRemove={async () => {
                  onRemoved(await api.removeDownload(d.track.id));
                }}
              />
            ))}
          </div>
        )
      ) : (
        <>
          {localLibrary.folders.length > 0 && (
            <div className="chip-row" style={{ marginBottom: 16 }}>
              {localLibrary.folders.map((f) => (
                <span key={f.path} className="chip" style={{ gap: 8 }}>
                  <HardDrive size={12} />
                  <span>{f.path} ({f.track_count})</span>
                  <button
                    type="button"
                    aria-label={`Remove folder ${f.path}`}
                    title="Remove folder from Sonora"
                    style={{ display: "inline-flex", opacity: 0.72 }}
                    onClick={async () => {
                      const next = await api.removeLocalFolder(f.path);
                      onLocalUpdated(next);
                    }}
                  >
                    <X size={12} />
                  </button>
                </span>
              ))}
            </div>
          )}

          {localLibrary.tracks.length === 0 ? (
            <div className="empty-state">
              <HardDrive size={22} />
              <p>Add any local FLAC, ALAC, WAV, AIFF, or MP3 album folder. Pure-Rust Symphonia reads tags and plays lossless directly offline.</p>
            </div>
          ) : (
            <div className="track-list">
              {localLibrary.tracks.map((lt, idx) => (
                <TrackRow
                  key={lt.track.id}
                  index={idx}
                  track={{
                    ...lt.track,
                    album_name: lt.track.album_name
                      ? `${lt.track.album_name} · ${lt.format_label}`
                      : lt.format_label,
                  }}
                  active={currentSongId === lt.track.id}
                  liked={likedIds.has(lt.track.id)}
                  downloaded
                  compact={compact}
                  showAlbum
                  onPlay={() => onPlayList(localTracks, idx)}
                  onToggleLike={() => onToggleLike(lt.track)}
                  onOpenArtist={onOpenArtist}
                  onOpenAlbum={onOpenAlbum}
                  onContextMenu={onContextMenu}
                />
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
};

const RECENT_SEARCHES_KEY = "sonora_recent_searches_v1";

function loadRecentSearches(): string[] {
  try {
    const raw = window.localStorage.getItem(RECENT_SEARCHES_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((x) => typeof x === "string").slice(0, 10) : [];
  } catch {
    return [];
  }
}

function saveRecentSearch(term: string): string[] {
  const clean = term.trim();
  if (!clean) return loadRecentSearches();
  const next = [clean, ...loadRecentSearches().filter((x) => x.toLowerCase() !== clean.toLowerCase())].slice(
    0,
    10
  );
  try {
    window.localStorage.setItem(RECENT_SEARCHES_KEY, JSON.stringify(next));
  } catch {
    // ignore storage quota errors
  }
  return next;
}

export const SearchView: React.FC<{
  query: string;
  bundle: SearchBundle | null;
  searching: boolean;
  explorePage?: BrowsePage | null;
  tasteTracks?: Track[];
  recentTracks?: Track[];
  likedIds: Set<string>;
  downloadedIds: Set<string>;
  currentSongId: string | null;
  playing?: boolean;
  compact: boolean;
  onQueryChange: (q: string) => void;
  onSubmit: (q: string) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onTogglePlay?: () => void;
  onToggleLike: (track: Track) => void;
  onDownload: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenBrowse: (title: string, browseId: string, params?: string | null) => void;
  onOpenShelfItem?: (item: ShelfItem) => void;
  onPlayShelfItem?: (item: ShelfItem) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
  onCollectionContextMenu?: (e: React.MouseEvent, item: ShelfItem) => void;
}> = ({
  query,
  bundle,
  searching,
  explorePage = null,
  tasteTracks = [],
  recentTracks = [],
  likedIds,
  downloadedIds,
  currentSongId,
  playing = false,
  compact,
  onQueryChange,
  onSubmit,
  onPlayList,
  onTogglePlay,
  onToggleLike,
  onDownload,
  onOpenArtist,
  onOpenBrowse,
  onOpenShelfItem,
  onPlayShelfItem,
  onContextMenu,
  onCollectionContextMenu,
}) => {
  const [filter, setFilter] = useState<"all" | "songs" | "videos" | "albums" | "artists" | "playlists">("all");
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [showSuggestions, setShowSuggestions] = useState(false);
  const [recentQueries, setRecentQueries] = useState<string[]>(() => loadRecentSearches());

  const commitSearch = (q: string) => {
    const clean = q.trim();
    if (!clean) return;
    setRecentQueries(saveRecentSearch(clean));
    setShowSuggestions(false);
    onSubmit(clean);
  };

  const removeRecentQuery = (term: string) => {
    const next = recentQueries.filter((x) => x !== term);
    setRecentQueries(next);
    try {
      window.localStorage.setItem(RECENT_SEARCHES_KEY, JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const clearRecentQueries = () => {
    setRecentQueries([]);
    try {
      window.localStorage.removeItem(RECENT_SEARCHES_KEY);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) {
      setSuggestions([]);
      return;
    }
    let cancelled = false;
    const t = window.setTimeout(() => {
      api
        .searchSuggestions(q)
        .then((res) => {
          if (!cancelled) setSuggestions(res.slice(0, 8));
        })
        .catch(() => {});
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [query]);

  const hasResults =
    Boolean(bundle) &&
    Boolean(
      bundle!.songs.length > 0 ||
        (bundle!.videos && bundle!.videos.length > 0) ||
        bundle!.albums.length > 0 ||
        bundle!.artists.length > 0 ||
        bundle!.playlists.length > 0 ||
        bundle!.top_track ||
        bundle!.top_item
    );
  const showDiscoverStage = !searching && (!query.trim() || !hasResults);
  const discoverPicks = (tasteTracks.length > 0 ? tasteTracks : recentTracks).slice(0, 6);
  const moods: MoodGenreItem[] = explorePage?.moods ?? [];

  return (
    <div className="view-enter search-discover-page">
      <div className="search-stage-header">
        <div>
          <div className="home-metal-eyebrow">Catalogue &amp; Discovery</div>
          <h1 className="hero-title">{showDiscoverStage ? "Search & Discover" : "Search"}</h1>
        </div>
        {hasResults && (
          <RubberSegment<"all" | "songs" | "videos" | "albums" | "artists" | "playlists">
            size="sm"
            equalSlots={false}
            aria-label="Search category"
            value={filter}
            onChange={setFilter}
            items={[
              { value: "all", label: "All" },
              { value: "songs", label: "Songs" },
              { value: "videos", label: "Videos" },
              { value: "albums", label: "Albums" },
              { value: "artists", label: "Artists" },
              { value: "playlists", label: "Playlists" },
            ]}
          />
        )}
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          commitSearch(query);
        }}
        className="search-command-bar search-suggest-anchor"
      >
        <Search size={17} className="search-command-icon" />
        <input
          className="search-command-input"
          value={query}
          onFocus={() => setShowSuggestions(true)}
          onBlur={() => window.setTimeout(() => setShowSuggestions(false), 160)}
          onChange={(e) => {
            onQueryChange(e.target.value);
            setShowSuggestions(true);
          }}
          placeholder="What do you want to play?"
          autoFocus
        />
        {query.length > 0 && (
          <button
            type="button"
            className="search-command-clear"
            aria-label="Clear search"
            onClick={() => {
              onQueryChange("");
              setSuggestions([]);
            }}
          >
            <X size={14} />
          </button>
        )}
        <button type="submit" className="search-command-submit" disabled={searching || !query.trim()}>
          {searching ? "Searching" : "Search"}
        </button>

        {showSuggestions && suggestions.length > 0 && (
          <div className="search-suggest-menu">
            {suggestions.map((sug) => (
              <button
                key={sug}
                type="button"
                className="search-suggest-item"
                onMouseDown={(e) => {
                  e.preventDefault();
                  onQueryChange(sug);
                  commitSearch(sug);
                }}
              >
                <Search size={13} />
                <span>{sug}</span>
              </button>
            ))}
          </div>
        )}
      </form>

      {searching && (
        <div className="search-loading-banner">
          <RefreshCw size={15} className="spin" />
          <span>Searching across songs, albums, artists, and playlists...</span>
        </div>
      )}

      {showDiscoverStage && (
        <div className="search-discover-body">
          {recentQueries.length > 0 && (
            <section className="section-block">
              <div className="metal-section-head">
                <h2 className="section-heading">Recent searches</h2>
                <span className="metal-section-rule" />
                <button
                  type="button"
                  className="search-clear-history-btn"
                  onClick={clearRecentQueries}
                >
                  Clear all
                </button>
              </div>
              <div className="recent-search-chips">
                {recentQueries.map((term) => (
                  <div key={term} className="recent-search-pill">
                    <button
                      type="button"
                      className="recent-search-trigger"
                      onClick={() => {
                        onQueryChange(term);
                        commitSearch(term);
                      }}
                    >
                      <Clock size={12} />
                      <span>{term}</span>
                    </button>
                    <button
                      type="button"
                      className="recent-search-remove"
                      aria-label={`Remove ${term}`}
                      onClick={() => removeRecentQuery(term)}
                    >
                      <X size={12} />
                    </button>
                  </div>
                ))}
              </div>
            </section>
          )}

          {discoverPicks.length > 0 && (
            <section className="section-block">
              <div className="metal-section-head">
                <h2 className="section-heading">Jump right in</h2>
                <span className="metal-section-rule" />
              </div>
              <div className="quick-grid">
                {discoverPicks.map((t, idx) => (
                  <TrackRow
                    key={`disc-pick-${t.id}-${idx}`}
                    track={t}
                    active={currentSongId === t.id}
                    liked={likedIds.has(t.id)}
                    downloaded={downloadedIds.has(t.id)}
                    compact={compact}
                    onPlay={() => onPlayList(discoverPicks, idx)}
                    onToggleLike={() => onToggleLike(t)}
                    onOpenArtist={onOpenArtist}
                    onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                    onDownload={() => onDownload(t)}
                    onContextMenu={onContextMenu}
                  />
                ))}
              </div>
            </section>
          )}

          {moods.length > 0 && (
            <section className="section-block">
              <div className="metal-section-head">
                <h2 className="section-heading">Browse moods &amp; genres</h2>
                <span className="metal-section-rule" />
              </div>
              <div className="discover-genre-grid">
                {moods.slice(0, 20).map((m, mi) => {
                  const stripeHex = m.color_stripe
                    ? `#${(m.color_stripe & 0x00ffffff).toString(16).padStart(6, "0")}`
                    : "#c4c6c6";
                  return (
                    <button
                      key={`${m.label}-${mi}`}
                      type="button"
                      className="discover-genre-tile"
                      style={{ "--genre-accent": stripeHex } as React.CSSProperties}
                      onClick={() => onOpenBrowse(m.label, m.browse_id, m.params)}
                    >
                      <span className="discover-genre-rule" />
                      <span className="discover-genre-label">{m.label}</span>
                    </button>
                  );
                })}
              </div>
            </section>
          )}

          {explorePage?.sections.slice(0, 3).map((sec, si) => (
            <ShelfSection
              key={`disc-sec-${sec.title}-${si}`}
              title={sec.title || "Trending now"}
              layout="carousel"
            >
              {sec.items.map((item, j) => {
                const artistCard =
                  Boolean(item.is_artist) ||
                  Boolean(item.browse_id?.startsWith("UC") && !item.video_id && !item.playlist_id);
                return (
                  <ShelfCard
                    key={`disc-it-${item.title}-${j}`}
                    title={item.title}
                    subtitle={item.subtitle}
                    coverUrl={item.thumbnail_url}
                    videoId={item.video_id}
                    round={artistCard}
                    artistFallback={artistCard}
                    sizePx={480}
                    onOpen={() => {
                      if (onOpenShelfItem) onOpenShelfItem(item);
                      else if (artistCard && item.browse_id) onOpenArtist(item.title, item.browse_id);
                      else if (item.browse_id) onOpenBrowse(item.title, item.browse_id, item.params);
                    }}
                    onPlay={
                      artistCard || !onPlayShelfItem ? undefined : () => onPlayShelfItem(item)
                    }
                    onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
                  />
                );
              })}
            </ShelfSection>
          ))}
        </div>
      )}

      {!showDiscoverStage && bundle && filter === "all" && (bundle.top_track || bundle.top_item || bundle.songs.length > 0) && (
        <div className="search-all-hero-grid">
          {(bundle.top_track || bundle.top_item) && (
            <div className="search-top-spotlight-col">
              <h2 className="section-heading">Top result</h2>
              {bundle.top_track ? (
                <div
                  role="button"
                  tabIndex={0}
                  className="search-top-result-card"
                  onClick={() => onPlayList([bundle.top_track!], 0)}
                  onContextMenu={(e) => {
                    if (onContextMenu) {
                      e.preventDefault();
                      onContextMenu(e, bundle.top_track!);
                    }
                  }}
                >
                  <CoverArt
                    src={bundle.top_track.thumbnail_url}
                    videoId={bundle.top_track.id}
                    fallbackArtist={bundle.top_track.artist}
                    title={bundle.top_track.title}
                    className="search-top-result-art"
                    sizePx={360}
                  />
                  <div className="search-top-result-title">{bundle.top_track.title}</div>
                  <div className="search-top-result-sub">
                    <span className="search-top-result-kind">Song</span>
                    <span>{bundle.top_track.artist}</span>
                  </div>
                  <button
                    type="button"
                    className="search-top-result-play"
                    aria-label={`Play ${bundle.top_track.title}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      if (currentSongId === bundle.top_track!.id && onTogglePlay) {
                        onTogglePlay();
                      } else {
                        onPlayList([bundle.top_track!], 0);
                      }
                    }}
                  >
                    {currentSongId === bundle.top_track.id && playing ? (
                      <WaveformBars playing size="sm" />
                    ) : (
                      <TransportPlayGlyph size={18} />
                    )}
                  </button>
                </div>
              ) : (
                bundle.top_item && (() => {
                  const ti = bundle.top_item!;
                  const isArtist =
                    Boolean(ti.is_artist) ||
                    (!ti.video_id && !ti.playlist_id && Boolean(ti.browse_id?.startsWith("UC")));
                  return (
                    <div
                      role="button"
                      tabIndex={0}
                      className="search-top-result-card"
                      onClick={() => {
                        if (isArtist && ti.browse_id) {
                          onOpenArtist(ti.title, ti.browse_id);
                        } else if (ti.browse_id) {
                          onOpenBrowse(ti.title, ti.browse_id, ti.params);
                        }
                      }}
                    >
                      <CoverArt
                        src={ti.thumbnail_url}
                        title={ti.title}
                        fallbackArtist={ti.subtitle}
                        className={`search-top-result-art${isArtist ? " is-round" : ""}`}
                        round={isArtist}
                        artistFallback={isArtist}
                        sizePx={360}
                      />
                      <div className="search-top-result-title">{ti.title}</div>
                      <div className="search-top-result-sub">
                        <span className="search-top-result-kind">{isArtist ? "Artist" : "Collection"}</span>
                        {ti.subtitle && <span>{ti.subtitle}</span>}
                      </div>
                    </div>
                  );
                })()
              )}
            </div>
          )}

          {bundle.songs.length > 0 && (
            <div className="search-top-songs-col">
              <h2 className="section-heading">Songs</h2>
              <div className="track-list">
                {bundle.songs.slice(0, 4).map((t, idx) => (
                  <TrackRow
                    key={`top-s-${t.id}-${idx}`}
                    track={t}
                    active={currentSongId === t.id}
                    liked={likedIds.has(t.id)}
                    downloaded={downloadedIds.has(t.id)}
                    compact={compact}
                    onPlay={() => onPlayList(bundle.songs, idx)}
                    onToggleLike={() => onToggleLike(t)}
                    onOpenArtist={onOpenArtist}
                    onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                    onDownload={() => onDownload(t)}
                    onContextMenu={onContextMenu}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {!showDiscoverStage && bundle && filter === "songs" && bundle.songs.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Songs</h2>
          <div className="track-list">
            {bundle.songs.map((t, idx) => (
              <TrackRow
                key={`${t.id}-${idx}`}
                index={idx}
                track={t}
                active={currentSongId === t.id}
                liked={likedIds.has(t.id)}
                downloaded={downloadedIds.has(t.id)}
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(bundle.songs, idx)}
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                onDownload={() => onDownload(t)}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && filter === "all" && bundle.songs.length > 4 && (
        <section className="section-block">
          <h2 className="section-heading">More songs</h2>
          <div className="track-list">
            {bundle.songs.slice(4, 10).map((t, off) => {
              const idx = 4 + off;
              return (
                <TrackRow
                  key={`more-s-${t.id}-${idx}`}
                  index={idx}
                  track={t}
                  active={currentSongId === t.id}
                  liked={likedIds.has(t.id)}
                  downloaded={downloadedIds.has(t.id)}
                  compact={compact}
                  showAlbum
                  onPlay={() => onPlayList(bundle.songs, idx)}
                  onToggleLike={() => onToggleLike(t)}
                  onOpenArtist={onOpenArtist}
                  onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                  onDownload={() => onDownload(t)}
                  onContextMenu={onContextMenu}
                />
              );
            })}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "artists") && bundle.artists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Artists</h2>
          <div className="shelf-grid">
            {bundle.artists.map((item, i) => (
              <ShelfCard
                key={`${item.browse_id ?? item.title}-${i}`}
                title={item.title}
                subtitle={item.subtitle || "Artist"}
                coverUrl={item.thumbnail_url}
                round
                artistFallback
                sizePx={480}
                onOpen={() => onOpenArtist(item.title, item.browse_id)}
                onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "albums") && bundle.albums.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Albums</h2>
          <div className="shelf-grid">
            {bundle.albums.map((item, i) => (
              <ShelfCard
                key={`${item.browse_id ?? item.title}-${i}`}
                title={item.title}
                subtitle={item.subtitle}
                coverUrl={item.thumbnail_url}
                fallbackArtist={item.subtitle}
                sizePx={480}
                onOpen={() => item.browse_id && onOpenBrowse(item.title, item.browse_id, item.params)}
                onPlay={onPlayShelfItem ? () => onPlayShelfItem(item) : undefined}
                onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "playlists") && bundle.playlists.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Playlists</h2>
          <div className="shelf-grid">
            {bundle.playlists.map((item, i) => (
              <ShelfCard
                key={`${item.browse_id ?? item.title}-${i}`}
                title={item.title}
                subtitle={item.subtitle}
                coverUrl={item.thumbnail_url}
                fallbackArtist={item.subtitle}
                sizePx={480}
                onOpen={() => item.browse_id && onOpenBrowse(item.title, item.browse_id, item.params)}
                onPlay={onPlayShelfItem ? () => onPlayShelfItem(item) : undefined}
                onContextMenu={(e) => onCollectionContextMenu?.(e, item)}
              />
            ))}
          </div>
        </section>
      )}

      {!showDiscoverStage && bundle && (filter === "all" || filter === "videos") && bundle.videos && bundle.videos.length > 0 && (
        <section className="section-block">
          <h2 className="section-heading">Music videos</h2>
          <div className="track-list">
            {(filter === "all" ? bundle.videos.slice(0, 4) : bundle.videos).map((t, idx) => (
              <TrackRow
                key={`vid-${t.id}-${idx}`}
                track={t}
                active={currentSongId === t.id}
                liked={likedIds.has(t.id)}
                downloaded={downloadedIds.has(t.id)}
                compact={compact}
                showAlbum
                onPlay={() => onPlayList(bundle.videos!, idx)}
                onToggleLike={() => onToggleLike(t)}
                onOpenArtist={onOpenArtist}
                onOpenAlbum={(title, id) => onOpenBrowse(title, id)}
                onDownload={() => onDownload(t)}
                onContextMenu={onContextMenu}
              />
            ))}
          </div>
        </section>
      )}
    </div>
  );
};
