import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  ChevronLeft,
  ChevronRight,
  Clock,
  Disc3,
  Download,
  FolderPlus,
  HardDrive,
  Layers,
  Pause,
  Play,
  Radio as RadioIcon,
  RefreshCw,
  Search,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { api } from "../api";
import { EmptyState, PageHeader } from "./PageChrome";
import { SonoraMark } from "../SonoraMark";
import { WrappedMusic } from "../audio/WrappedMusic";
import type {
  BrowsePage,
  DownloadedTrack,
  LocalLibraryBundle,
  MoodGenreItem,
  RadioStation,
  ReplayArtistCount,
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

const replayArtistCache = new Map<string, ShelfItem>();
const MAX_REPLAY_ARTIST_CACHE = 200;
function rememberReplayArtist(name: string, item: ShelfItem) {
  replayArtistCache.delete(name);
  replayArtistCache.set(name, item);
  if (replayArtistCache.size > MAX_REPLAY_ARTIST_CACHE) {
    const oldest = replayArtistCache.keys().next().value;
    if (oldest !== undefined) replayArtistCache.delete(oldest);
  }
}

function useReplayArtists(stats: ReplayStats | null) {
  const [items, setItems] = useState<Record<string, ShelfItem>>({});
  const names = JSON.stringify(stats?.top_artists.map((artist) => artist.artist) ?? []);
  useEffect(() => {
    let canceled = false;
    const load = async () => {
      for (const name of JSON.parse(names) as string[]) {
        if (canceled) break;
        const item = replayArtistCache.get(name) ?? await api.resolveArtist(name).catch(() => null);
        if (!item?.browse_id) continue;
        rememberReplayArtist(name, item);
        if (!canceled) setItems((previous) => ({ ...previous, [name]: item }));
      }
    };
    void load();
    return () => { canceled = true; };
  }, [names]);
  return items;
}

function playReplayArtist(artist: ReplayArtistCount, items: Record<string, ShelfItem>, play: (item: ShelfItem) => void) {
  const item = items[artist.artist];
  if (item) { play(item); return; }
  void api.resolveArtist(artist.artist).then((resolved) => {
    if (resolved?.browse_id) play(resolved);
    else if (artist.artist_id) play({ title: artist.artist, subtitle: "Artist", browse_id: artist.artist_id, thumbnail_url: artist.thumbnail_url, is_artist: true, is_explicit: false });
  }).catch(() => {
    if (artist.artist_id) play({ title: artist.artist, subtitle: "Artist", browse_id: artist.artist_id, thumbnail_url: artist.thumbnail_url, is_artist: true, is_explicit: false });
  });
}

function ListeningDayBars({ stats }: { stats: ReplayStats }) {
  const days = stats.weekday_heard_ms ?? [];
  const max = Math.max(1, ...days);
  return <div className="replay-weekdays">{["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((day, i) => <div key={day} className="portrait-meter"><div><span>{day}</span><strong>{Math.round((days[i] ?? 0) / 60_000)} min</strong></div><div className="podium-bar-track"><div className="podium-bar-fill" style={{ width: `${(days[i] ?? 0) / max * 100}%` }}/></div></div>)}</div>;
}

function ListeningHourBars({ values, unit = "min" }: { values: number[]; unit?: string }) {
  const hours = Array.from({length:24}, (_, hour) => values[hour] ?? 0);
  const max = Math.max(1, ...hours);
  return <div className="listening-hour-chart" aria-label={`Listening by hour in ${unit}`}>
    <div className="listening-hour-grid" aria-hidden="true"><span/><span/><span/><span/></div>
    <div className="wrapped-clock-bars">{hours.map((value, hour) => <div key={hour} className={`wrapped-clock-col${value > 0 && value === max ? " peak" : ""}`} title={`${formatHourLabel(hour)}: ${Math.round(unit === "min" ? value / 60000 : value)} ${unit}`}><div className="wrapped-clock-fill" style={{height:`${value / max * 100}%`,"--bar-index":hour} as React.CSSProperties}/></div>)}</div>
    <div className="listening-hour-labels"><span>12 am</span><span>6 am</span><span>12 pm</span><span>6 pm</span></div>
  </div>;
}

function WrappedCalendar({ stats, period }: { stats: ReplayStats; period: "year" | "month" | "all" }) {
  const biggest = Object.entries(stats.daily_heard_ms).sort((a,b) => b[1] - a[1])[0];
  const end = new Date();
  if (period === "all" && biggest) {
    const most = new Date(`${biggest[0]}T00:00:00`);
    const earliest = new Date(end.getFullYear(), end.getMonth() - 11, 1);
    if (most < earliest) end.setTime(most.getTime());
  }
  const start = new Date(end.getFullYear(), period === "year" ? 0 : end.getMonth() - 11, 1);
  const totalDays = Object.values(stats.daily_heard_ms);
  const max = Math.max(1, ...totalDays);
  const months = Array.from({ length: 12 }, (_, i) => new Date(start.getFullYear(), start.getMonth() + i, 1));
  return <div className="wrapped-calendar" aria-label="Daily listening calendar">{months.map((month) => {
    const year = month.getFullYear();
    const index = month.getMonth();
    const monthDays = new Date(year, index + 1, 0).getDate();
    return <div key={`${year}-${index}`} className="wrapped-calendar-month"><span>{month.toLocaleDateString(undefined, { month: "short" })}</span>{Array.from({ length: 31 }, (_, i) => {
      const day = i + 1;
      const date = `${year}-${String(index + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
      const heard = stats.daily_heard_ms[date] ?? 0;
      return <span key={date} title={day <= monthDays ? `${date}: ${Math.round(heard / 60_000)} min` : undefined} className={`wrapped-calendar-day${day > monthDays ? " is-empty" : ""}`} style={heard ? { opacity: 0.35 + 0.65 * heard / max, background: "var(--offwhite)" } : undefined}/>;
    })}</div>;
  })}</div>;
}

function useWrappedGenres(stats: ReplayStats | null) {
  const [genres, setGenres] = useState<Record<string, string | null>>({});
  const names = JSON.stringify(stats?.top_artists.slice(0, 25).map((artist) => artist.artist) ?? []);
  useEffect(() => {
    let active = true;
    const load = async () => {
      for (const name of JSON.parse(names) as string[]) {
        if (!active) break;
        try {
          const genre = await api.getArtistGenre(name);
          if (active) setGenres((old) => ({...old, [name]: genre}));
        } catch { break; }
      }
    };
    void load();
    return () => { active = false; };
  }, [names]);
  const totals = new Map<string, number>();
  for (const artist of stats?.top_artists ?? []) {
    const genre = genres[artist.artist];
    if (genre) totals.set(genre, (totals.get(genre) ?? 0) + artist.total_heard_ms);
  }
  return [...totals].sort((a,b) => b[1] - a[1]).slice(0,5);
}

function RadioArtwork({src}: {src?:string|null}) {
  const [failed,setFailed] = useState(false);
  useEffect(()=>setFailed(false),[src]);
  return src && !failed ? <img className="station-art" src={src} alt="" loading="lazy" onError={()=>setFailed(true)}/> : <div className="station-art placeholder"><RadioIcon size={22}/></div>;
}

export const RadioView: React.FC<{
  stations: RadioStation[];
  loading: boolean;
  activeStationUrl: string | null;
  countryCode?: string;
  onSearch: (q: string) => void;
  onPlayStation: (s: RadioStation) => void;
}> = ({ stations, loading, activeStationUrl, countryCode, onSearch, onPlayStation }) => {
  const [query, setQuery] = useState("");

  return (
    <div className="view-enter">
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

      <div className="station-mood-hub">
        <span className="inspector-section-kicker">Mood mixes</span>
        <div className="station-mood-chips">
          {[
            "Energy",
            "Feel Good",
            "Romantic",
            "Focus",
            "Sleep",
            "Sad Songs",
            "Party",
            "Chill",
            "Workout",
          ].map((mood) => (
            <button
              key={mood}
              type="button"
              className={`remix-preset-chip${query.toLowerCase() === mood.toLowerCase() ? " is-active" : ""}`}
              disabled={loading}
              onClick={() => {
                setQuery(mood);
                onSearch(mood);
              }}
            >
              {mood}
            </button>
          ))}
        </div>
      </div>

      <div className="station-filters">
        {[{label:"Your region",value:""},{label:"Worldwide",value:"worldwide"}, ...(countryCode === "IN" ? ["Delhi", "Red FM", "Radio City", "Radio Mirchi", "Big FM"].map(name=>({label:name,value:name})) : ["Pop", "Jazz", "News"].map(name=>({label:name,value:name})))].map(filter => <button key={filter.label} type="button" className={`pill-btn${query === filter.value ? " primary" : ""}`} disabled={loading} onClick={()=>{setQuery(filter.value);onSearch(filter.value);}}>{filter.label}</button>)}
      </div>
      {!stations.length ? <EmptyState icon={<RadioIcon size={26}/>} title={loading ? "Finding radio stations" : "No stations found"} description={loading ? "Loading available broadcasts." : "Try a station name, genre or country."}/> : <div className="station-grid">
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
                <RadioArtwork src={s.favicon}/>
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
      </div>}
    </div>
  );
};

function LastFmListeningClock({ hours, peakLabel, peakValue }: { hours: number[]; peakLabel: string; peakValue: number }) {
  const safe = hours.length === 24 ? hours : new Array(24).fill(0);
  const max = Math.max(1, ...safe);
  const cx = 86;
  const cy = 86;
  const rInner = 28;
  const rMax = 76;
  return (
    <div className="lastfm-clock-wrap">
      <svg className="lastfm-clock-svg" viewBox="0 0 172 172" role="img" aria-label={`Listening clock peaking at ${peakLabel}`}>
        <circle cx={cx} cy={cy} r={rMax} fill="rgba(255,255,255,0.03)" stroke="rgba(255,255,255,0.08)" strokeWidth="1" />
        <circle cx={cx} cy={cy} r={rInner} fill="rgba(16,18,24,0.85)" stroke="rgba(255,255,255,0.12)" strokeWidth="1" />
        {safe.map((val, hour) => {
          const ratio = val / max;
          const rOuter = rInner + 6 + ratio * (rMax - rInner - 8);
          const a0 = ((hour * 15 - 90 + 1.2) * Math.PI) / 180;
          const a1 = (((hour + 1) * 15 - 90 - 1.2) * Math.PI) / 180;
          const x0 = cx + rInner * Math.cos(a0);
          const y0 = cy + rInner * Math.sin(a0);
          const x1 = cx + rOuter * Math.cos(a0);
          const y1 = cy + rOuter * Math.sin(a0);
          const x2 = cx + rOuter * Math.cos(a1);
          const y2 = cy + rOuter * Math.sin(a1);
          const x3 = cx + rInner * Math.cos(a1);
          const y3 = cy + rInner * Math.sin(a1);
          const d = `M ${x0.toFixed(1)} ${y0.toFixed(1)} L ${x1.toFixed(1)} ${y1.toFixed(1)} A ${rOuter.toFixed(1)} ${rOuter.toFixed(1)} 0 0 1 ${x2.toFixed(1)} ${y2.toFixed(1)} L ${x3.toFixed(1)} ${y3.toFixed(1)} A ${rInner} ${rInner} 0 0 0 ${x0.toFixed(1)} ${y0.toFixed(1)} Z`;
          const isPeak = val > 0 && val === max;
          return (
            <path
              key={hour}
              d={d}
              fill={isPeak ? "#38bdf8" : val > 0 ? `rgba(56, 189, 248, ${(0.18 + ratio * 0.62).toFixed(2)})` : "rgba(255,255,255,0.04)"}
            >
              <title>{`${formatHourLabel(hour)}: ${Math.round(val / 60_000).toLocaleString()} min`}</title>
            </path>
          );
        })}
        <text x={cx} y={cy - 12} textAnchor="middle" fill="rgba(244,244,241,0.52)" fontSize="8">00</text>
        <text x={cx + 15} y={cy + 3} textAnchor="middle" fill="rgba(244,244,241,0.52)" fontSize="8">06</text>
        <text x={cx} y={cy + 18} textAnchor="middle" fill="rgba(244,244,241,0.52)" fontSize="8">12</text>
        <text x={cx - 15} y={cy + 3} textAnchor="middle" fill="rgba(244,244,241,0.52)" fontSize="8">18</text>
      </svg>
      <div className="lastfm-clock-stats">
        <div>
          <span className="stat-label">Busiest hour</span>
          <strong className="lastfm-clock-value">{peakLabel}</strong>
        </div>
        <div>
          <span className="stat-label">Time in peak hour</span>
          <strong className="lastfm-clock-value is-sky">{Math.round(peakValue / 60_000).toLocaleString()} min</strong>
        </div>
      </div>
    </div>
  );
}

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
  mode: "replay" | "wrapped" | "profile";
  navigation: React.ReactNode;
  onOpenWrapped: () => void;
  historyLinked: boolean;
  historyLastContact: number | null;
  stats: ReplayStats | null;
  days: number;
  likedIds: Set<string>;
  currentSongId: string | null;
  playbackBusy: boolean;
  onTogglePlayback: () => void;
  compact: boolean;
  onChangeDays: (d: number) => void;
  onPlayList: (tracks: Track[], idx: number) => void;
  onToggleLike: (track: Track) => void;
  onOpenArtist: (name: string, id?: string | null) => void;
  onOpenAlbum?: (title: string, id: string) => void;
  onPlayCollection: (item: ShelfItem) => void;
  onContextMenu?: (e: React.MouseEvent, track: Track) => void;
}> = ({
  mode,
  navigation,
  onOpenWrapped,
  historyLinked,
  historyLastContact,
  stats: replayStats,
  days,
  likedIds,
  currentSongId,
  playbackBusy,
  onTogglePlayback,
  compact,
  onChangeDays,
  onPlayList,
  onToggleLike,
  onOpenArtist,
  onOpenAlbum,
  onPlayCollection,
  onContextMenu,
}) => {
  const listening = mode === "profile";
  const wrapped = mode === "wrapped";
  const [wrappedPeriod, setWrappedPeriod] = useState<"year" | "month" | "all">("year");
  const [wrappedStats, setWrappedStats] = useState<ReplayStats | null>(null);
  const [wrappedError, setWrappedError] = useState(false);
  const [storyOpen, setStoryOpen] = useState(false);
  const [storySnapshot, setStorySnapshot] = useState<ReplayStats | null>(null);
  const liveStats = wrapped ? wrappedStats : replayStats;
  const stats = storyOpen && storySnapshot ? storySnapshot : liveStats;
  useEffect(() => {
    if (!wrapped) return;
    let active = true;
    setWrappedError(false);
    api.getWrappedStats(wrappedPeriod).then((value) => { if (active) setWrappedStats(value); }).catch(() => { if (active) setWrappedError(true); });
    return () => { active = false; };
  }, [wrapped, wrappedPeriod, replayStats]);
  const [portrait, setPortrait] = useState<ReplayStats | null>(null);
  const [portraitError, setPortraitError] = useState(false);
  useEffect(() => {
    if (!listening) return;
    let active = true;
    setPortraitError(false);
    api.getReplayStats(90).then((value) => { if (active) setPortrait(value); }).catch(() => { if (active) setPortraitError(true); });
    return () => { active = false; };
  }, [listening, replayStats]);
  const [slideIdx, setSlideIdx] = useState(0);
  const [showAllReplaySongs, setShowAllReplaySongs] = useState(false);
  const [storyPaused, setStoryPaused] = useState(false);
  const [storyProgress, setStoryProgress] = useState(0);
  const [reducedStoryMotion] = useState(() => window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  const [storyGenres, setStoryGenres] = useState<[string, number][]>([]);
  const [storyMusicEnabled, setStoryMusicEnabled] = useState(() => localStorage.getItem("sonora:wrapped-music") !== "off");
  const [musicUnavailable, setMusicUnavailable] = useState(false);
  const musicRef = useRef<WrappedMusic | null>(null);
  const resumeTrack = useRef<string | null>(null);
  const playbackRef = useRef({ currentSongId, playbackBusy, onTogglePlayback });
  playbackRef.current = { currentSongId, playbackBusy, onTogglePlayback };
  const genreStats = useWrappedGenres(wrapped ? liveStats : null);

  useEffect(() => {
    if (!wrapped || !storyOpen) return;
    const update = () => musicRef.current?.setAudible(storyMusicEnabled && !playbackBusy && !document.hidden);
    update();
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, [wrapped, storyOpen, storyMusicEnabled, playbackBusy]);
  useEffect(() => {
    if (!storyOpen) return;
    return () => {
      musicRef.current?.close(); musicRef.current = null;
      const previous = resumeTrack.current;
      resumeTrack.current = null;
      const playback = playbackRef.current;
      if (previous && previous === playback.currentSongId && !playback.playbackBusy) playback.onTogglePlayback();
    };
  }, [storyOpen]);
  useEffect(() => {
    if (resumeTrack.current && resumeTrack.current !== currentSongId) resumeTrack.current = null;
  }, [currentSongId]);

  const startStory = () => {
    setStoryGenres(genreStats);
    setStorySnapshot(liveStats);
    setSlideIdx(0); setStoryPaused(false); setStoryOpen(true);
    if (wrapped) {
      setMusicUnavailable(false);
      try {
        musicRef.current?.close();
        musicRef.current = new WrappedMusic();
        if (storyMusicEnabled && !playbackBusy) musicRef.current.setAudible(true);
      } catch { setMusicUnavailable(true); }
    }
  };

  const totalMinutes = stats ? Math.floor(stats.total_heard_ms / 60_000) : 0;
  const totalHours = (totalMinutes / 60).toFixed(1);
  const tracksOnly = stats?.top_tracks.map((x) => x.track) ?? [];
  const topTrack = stats?.top_tracks[0] ?? null;
  const artistItems = useReplayArtists(listening ? portrait : stats);
  const topArtist = stats?.top_artists[0] ?? null;
  const topArtistPhoto = topArtist ? artistItems[topArtist.artist]?.thumbnail_url : null;
  const hourBuckets = stats?.hour_heard_ms?.length === 24 ? stats.hour_heard_ms : new Array(24).fill(0);
  const maxHour = Math.max(1, ...hourBuckets);
  const persona = describeListeningPersona(hourBuckets);
  const daysLabel = wrapped ? (wrappedPeriod === "year" ? String(new Date().getFullYear()) : wrappedPeriod === "month" ? "Last 30 days" : "All time") : days === 7 ? "This week" : days === 30 ? new Date().toLocaleDateString(undefined,{month:"long",year:"numeric"}) : days === 365 ? String(new Date().getFullYear()) : "All time";
  const heroArt = upgradeThumbUrl(
    topArtistPhoto ?? topArtist?.thumbnail_url ?? tracksOnly[0]?.thumbnail_url,
    720
  );
  const biggestDay = Object.entries(stats?.daily_heard_ms ?? {}).sort((a, b) => b[1] - a[1])[0];
  const storySlides = ["intro", ...(totalMinutes > 0 ? ["minutes"] : []), ...(biggestDay && biggestDay[1] > 0 && Object.keys(stats?.daily_heard_ms ?? {}).length >= 2 ? ["day"] : []), ...(totalMinutes > 0 ? ["clock"] : []), ...(wrapped && storyGenres.length >= 3 ? ["genres"] : []), ...(topArtist ? ["artist"] : []), ...(stats && stats.top_artists.length >= 3 ? ["artists"] : []), ...(topTrack ? ["song"] : []), ...(stats && stats.top_tracks.length >= 3 ? ["songs"] : []), ...(stats && stats.top_albums.length >= 3 ? ["albums"] : []), "summary"];
  const storySlidesCount = storySlides.length;
  const currentSlide = storySlides[slideIdx];
  const storyHues: Record<string, number> = { intro:300, minutes:345, day:145, clock:175, genres:15, artist:160, artists:115, song:235, songs:320, albums:180, summary:290 };
  const slideArtwork = currentSlide === "song" || currentSlide === "songs" ? topTrack?.track.thumbnail_url :
    currentSlide === "albums" ? stats?.top_albums[0]?.thumbnail_url : heroArt;
  useEffect(() => {
    if (storyOpen && wrapped && ["intro", "minutes", "day", "clock"].includes(currentSlide) && storyGenres.length < 3 && genreStats.length >= 3) {
      setStoryGenres(genreStats);
    }
  }, [storyOpen, wrapped, currentSlide, storyGenres.length, genreStats]);

  useEffect(() => { setStoryProgress(0); }, [slideIdx, storyOpen]);
  const storyCountFraction = reducedStoryMotion ? 1 : 1 - Math.pow(1 - Math.min(1, storyProgress * 3), 3);
  useEffect(() => {
    if (!storyOpen || storyPaused || slideIdx >= storySlidesCount - 1) return;
    const durations: Record<string, number> = { intro: 6500, minutes: 6500, day: 7000, clock: 7000, genres: 6500, artist: 9000, artists: 7000, song: 9500, songs: 7000, albums: 7000 };
    const duration = durations[currentSlide] ?? 7000;
    let last = performance.now();
    const interval = window.setInterval(() => {
      const now = performance.now();
      if (!document.hidden) setStoryProgress(progress => Math.min(1, progress + Math.min(now - last, 250) / duration));
      last = now;
    }, 50);
    return () => window.clearInterval(interval);
  }, [storyOpen, storyPaused, slideIdx, storySlidesCount, currentSlide]);
  useEffect(() => {
    if (storyOpen && storyProgress >= 1 && slideIdx < storySlidesCount - 1) {
      setStoryProgress(0);
      setSlideIdx((i) => i + 1);
    }
  }, [storyOpen, storyProgress, slideIdx, storySlidesCount]);

  useEffect(() => {
    if (!storyOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setStoryOpen(false);
      else if (e.key === "ArrowRight") {
        e.preventDefault();
        setSlideIdx((i) => Math.min(storySlidesCount - 1, i + 1));
      } else if (e.key === " " && !(e.target instanceof HTMLButtonElement)) {
        e.preventDefault();
        setStoryPaused((value) => !value);
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        setSlideIdx((i) => Math.max(0, i - 1));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [storyOpen, storySlidesCount]);

  return (
    <div className={`listening-view ${wrapped ? "wrapped-page" : listening ? "profile-page" : "replay-page"}`}>
      <PageHeader title={listening ? "Your listening" : wrapped ? "Wrapped" : "Replay"} tabs={navigation} description={historyLinked ? (historyLastContact ? `Connected device history \u00b7 Last sync ${new Date(historyLastContact).toLocaleString(undefined,{dateStyle:"medium",timeStyle:"short"})}` : "Connected device history \u00b7 Waiting for sync") : "Stored listening history"}/>
      {listening ? <ListeningPortrait stats={portrait} failed={portraitError} onOpenArtist={onOpenArtist} artistItems={artistItems} onPlayCollection={onPlayCollection}/> : <>
        {wrapped ? <>
          <div className="listening-period"><RubberSegment<"year" | "month" | "all"> size="sm" equalSlots={false} aria-label="Wrapped period" value={wrappedPeriod} onChange={(period) => { if(period !== wrappedPeriod){setStoryOpen(false);setSlideIdx(0);setWrappedStats(null);setWrappedPeriod(period);} }} items={[{value:"year",label:"This year"},{value:"month",label:"Last 30 days"},{value:"all",label:"All time"}]}/></div>
          {!stats ? <EmptyState icon={<Layers size={28}/>} title={wrappedError ? "Wrapped unavailable" : "Gathering your listening story"} description={wrappedError ? "Choose a different period to retry." : "Bringing your listening history together."}/> : stats.total_plays === 0 ? <EmptyState icon={<Layers size={28}/>} title="Your story starts with music" description="Listen to a few songs, or choose a longer period."/> : !storyOpen && <section className="wrapped-cover-stage">
            <div className="wrapped-cover-wall" aria-hidden="true">{stats.top_tracks.slice(0,24).map(entry=><CoverArt key={entry.track.id} src={entry.track.thumbnail_url} title={entry.track.title} sizePx={240}/>)}</div>
            <div className="wrapped-cover-shade"/>
            <div className="wrapped-cover-content"><span className="detail-kind">Sonora Wrapped</span><h2>{wrappedPeriod === "year" ? daysLabel : wrappedPeriod === "month" ? "30 days" : "All time"}</h2><p>{wrappedPeriod === "year" ? "Your year in music" : "Your time in music"}, told as a story.</p><button type="button" className="pill-btn primary" onClick={startStory}><Play size={17} fill="currentColor"/> Play your story</button><button type="button" className="pill-btn wrapped-poster-button" onClick={()=>exportWrappedPosterPng(stats,daysLabel,persona.archetype)}><Download size={14}/> Save poster</button></div>
          </section>}
        </> : <>
          <div className="listening-period"><p>{daysLabel}</p><RubberSegment size="sm" equalSlots={false} aria-label="Replay period" value={String(days)} onChange={d=>{setShowAllReplaySongs(false);onChangeDays(Number(d));}} items={[{value:"7",label:"Weekly"},{value:"30",label:"Monthly"},{value:"365",label:"Yearly"},{value:"0",label:"Lifetime"}]}/></div>
          {!stats ? <EmptyState icon={<Clock size={25}/>} title="Loading Replay" description="Calculating your listening history."/> : stats.total_plays === 0 ? <EmptyState icon={<Clock size={28}/>} title="A quiet period" description="Your listening will appear here as you play music." action={days!==0?<button type="button" className="pill-btn" onClick={()=>onChangeDays(0)}>View lifetime</button>:undefined}/> : <>
            <section className="replay-headline"><div className="replay-primary-number"><span className="detail-kind">Time listened</span><strong>{totalMinutes.toLocaleString()}</strong><span>minutes · {totalHours} hours</span></div><div className="replay-figures">{[[stats.total_plays,"Plays","accent-rose"],[stats.unique_tracks,"Songs","accent-sky"],[stats.unique_artists,"Artists","accent-lilac"],[stats.unique_albums,"Albums","accent-mint"]].map(([value,label,tone])=><div key={label} className={`replay-figure-card ${tone}`}><strong>{Number(value).toLocaleString()}</strong><span>{label}</span></div>)}</div></section>
            <section className="replay-play-card"><div className="replay-play-art">{stats.top_tracks.slice(0,4).map(entry=><CoverArt key={entry.track.id} src={entry.track.thumbnail_url} title={entry.track.title} sizePx={240}/>)}</div><div className="replay-play-info"><h2>Play your Replay</h2><p>{daysLabel} in music</p><div className="replay-play-actions"><button type="button" className="pill-btn primary" onClick={startStory}><Layers size={15}/> Watch Replay</button><button type="button" className="pill-btn" onClick={()=>onPlayList(tracksOnly,0)}><Play size={15} fill="currentColor"/> Play mix</button></div></div></section>
            {stats.top_tracks.length > 0 && <section className="section-block"><div className="section-head"><div><h2 className="section-heading">Top songs</h2><p className="section-sub">{stats.unique_tracks} songs played</p></div>{stats.top_tracks.length>5&&<button className="pill-btn" type="button" onClick={()=>setShowAllReplaySongs(value=>!value)}>{showAllReplaySongs?"Show fewer":`Show all ${stats.top_tracks.length}`}</button>}</div><div className="track-list">{stats.top_tracks.slice(0,showAllReplaySongs?undefined:5).map((entry,idx)=><TrackRow key={entry.track.id} index={idx} track={entry.track} active={currentSongId===entry.track.id} liked={likedIds.has(entry.track.id)} compact={compact} showAlbum playCount={`${entry.play_count} plays · ${Math.round(entry.total_heard_ms/60000)} min`} onPlay={()=>onPlayList(tracksOnly,idx)} onToggleLike={()=>onToggleLike(entry.track)} onOpenArtist={onOpenArtist} onOpenAlbum={onOpenAlbum} onContextMenu={onContextMenu}/>)}</div></section>}
            {stats.top_artists.length > 0 && <ShelfSection title="Top artists" subtitle={`${stats.unique_artists} artists played`}>{stats.top_artists.slice(0,12).map(a=><ShelfCard key={a.artist} title={a.artist} subtitle={`${a.play_count} plays · ${Math.round(a.total_heard_ms/60000)} min`} coverUrl={artistItems[a.artist]?.thumbnail_url??a.thumbnail_url} round artistFallback sizePx={360} onOpen={()=>onOpenArtist(a.artist,artistItems[a.artist]?.browse_id??a.artist_id)} onPlay={()=>playReplayArtist(a,artistItems,onPlayCollection)}/>)}</ShelfSection>}
            {stats.top_albums.length > 0 && <ShelfSection title="Top albums" subtitle={`${stats.unique_albums} albums played`}>{stats.top_albums.slice(0,10).map(alb=><ShelfCard key={`${alb.album_id??alb.title}-${alb.artist}`} title={alb.title} subtitle={`${alb.artist} · ${alb.play_count} plays`} coverUrl={alb.thumbnail_url} sizePx={360} onOpen={()=>{if(alb.album_id&&onOpenAlbum)onOpenAlbum(alb.title,alb.album_id);else onOpenArtist(alb.artist);}} onPlay={alb.album_id?()=>onPlayCollection({title:alb.title,subtitle:alb.artist,browse_id:alb.album_id,thumbnail_url:alb.thumbnail_url,is_explicit:false}):undefined}/>)}</ShelfSection>}
            {stats.total_plays>=5&&<section className="section-block"><h2 className="section-heading">When you listen</h2><div className="portrait-panels replay-charts replay-charts-3"><div className="together-card"><h2>By hour</h2><p className="settings-desc">Most around {persona.peakLabel}</p><ListeningHourBars values={hourBuckets}/></div><div className="together-card"><h2>By day</h2><ListeningDayBars stats={stats}/></div><div className="together-card lastfm-clock-card"><h2>Listening clock</h2><LastFmListeningClock hours={hourBuckets} peakLabel={persona.peakLabel} peakValue={hourBuckets[persona.peakHour] ?? 0}/></div></div><div className="replay-facts replay-facts-4"><div className="stat-card accent-lilac"><span className="stat-label">Biggest day</span><div className="stat-value">{biggestDay ? new Date(`${biggestDay[0]}T00:00:00`).toLocaleDateString(undefined,{month:"long",day:"numeric"}) : "None"}</div><p className="settings-desc">{Math.round((biggestDay?.[1]??0)/60000).toLocaleString()} min</p></div><div className="stat-card accent-mint"><span className="stat-label">Days listening</span><div className="stat-value">{stats.active_days}</div><p className="settings-desc">{Math.round((stats.total_plays / Math.max(1, stats.active_days)))} avg plays / day</p></div><div className="stat-card accent-sky"><span className="stat-label">Daily average</span><div className="stat-value">{stats.active_days ? Math.round(totalMinutes / stats.active_days).toLocaleString() : 0} min</div><p className="settings-desc">{totalHours} total hours</p></div><div className="stat-card accent-rose"><span className="stat-label">Longest streak</span><div className="stat-value">{stats.longest_streak_days} days</div><p className="settings-desc">{stats.unique_artists} unique artists</p></div></div></section>}
            <button className="replay-wrapped-banner" type="button" onClick={onOpenWrapped}><div className="replay-wrapped-art" aria-hidden="true">{stats.top_tracks.slice(0,4).map(entry=><CoverArt key={entry.track.id} src={entry.track.thumbnail_url} title={entry.track.title} sizePx={180}/>)}</div><div><span className="detail-kind">Sonora Wrapped</span><h2>Your {new Date().getFullYear()} Wrapped</h2><p>Your year in music, told as a story.</p></div><ChevronRight size={24}/></button>
          </>}
        </>}
      {storyOpen && stats && createPortal(
        <div
          className="wrapped-story-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={wrapped ? "Sonora Wrapped story" : "Sonora Replay story"}
          onClick={() => setStoryOpen(false)}
        >
          <div className={`wrapped-story-card${storyPaused ? " story-paused" : ""}`} style={{"--story-hue":storyHues[currentSlide] ?? 290} as React.CSSProperties} onClick={(e) => e.stopPropagation()}>
            {slideArtwork && <img key={slideArtwork} className="wrapped-hero-blur" src={slideArtwork} alt="" aria-hidden="true" />}
            <div className="wrapped-story-scrim" />

            <div className="wrapped-story-top">
              <div className="wrapped-story-brand" aria-hidden="true">
                <SonoraMark size={18} />
                <span>Sonora</span>
              </div>
              <div className="wrapped-story-progress">
                {Array.from({ length: storySlidesCount }, (_, i) => (
                  <button
                    key={i}
                    type="button"
                    className="wrapped-story-bar"
                    aria-label={`Slide ${i + 1}`}
                    onClick={() => setSlideIdx(i)}
                  ><span style={{ width: `${i < slideIdx || (i === slideIdx && i === storySlidesCount - 1) ? 100 : i === slideIdx ? storyProgress * 100 : 0}%` }}/></button>
                ))}
              </div>
              {wrapped && !musicUnavailable && <button type="button" className="detail-circle-btn" aria-label={playbackBusy ? "Pause your track and use story music" : storyMusicEnabled ? "Mute story music" : "Enable story music"} title={playbackBusy ? "Use story music" : storyMusicEnabled ? "Mute story music" : "Enable story music"} onClick={() => {
                if (playbackBusy) {
                  resumeTrack.current = currentSongId;
                  onTogglePlayback();
                  setStoryMusicEnabled(true);
                  localStorage.setItem("sonora:wrapped-music", "on");
                } else {
                  const enabled = !storyMusicEnabled;
                  setStoryMusicEnabled(enabled);
                  localStorage.setItem("sonora:wrapped-music", enabled ? "on" : "off");
                }
              }}>{storyMusicEnabled && !playbackBusy ? <Volume2 size={16}/> : <VolumeX size={16}/>}</button>}
              <button type="button" className="detail-circle-btn" aria-label={storyPaused ? "Resume story" : "Pause story"} onClick={() => setStoryPaused((value) => !value)}>{storyPaused ? <Play size={16}/> : <Pause size={16}/>}</button>
              <button
                type="button"
                className="detail-circle-btn"
                aria-label="Close Wrapped story"
                onClick={() => setStoryOpen(false)}
              >
                <X size={16} />
              </button>
            </div>

            <div className={`wrapped-story-body slide-${currentSlide}`} key={currentSlide}>
              {currentSlide === "intro" && (
                <div className="wrapped-story-slide">
                  <h2 className="wrapped-story-title">{wrappedPeriod === "year" && wrapped ? `Your ${daysLabel} in Sonora` : `Your ${daysLabel.toLowerCase()} in Sonora`}</h2>
                  <div className="wrapped-intro-art"><div className="wrapped-story-cover-wall">{stats.top_tracks.slice(0, 12).map((entry) => <CoverArt key={entry.track.id} src={entry.track.thumbnail_url} title={entry.track.title} sizePx={240}/>)}</div><strong>{wrapped && wrappedPeriod === "month" ? "30 days" : daysLabel}</strong></div>
                  <p className="wrapped-story-sub">Here's how your time in Sonora sounded.</p>
                </div>
              )}

              {currentSlide === "minutes" && (
                <div className="wrapped-story-slide">
                  <h2 className="wrapped-story-title">Your time with music</h2>
                  <div className="wrapped-minute-orbit"><div className="wrapped-story-minutes">{Math.round(totalMinutes * storyCountFraction).toLocaleString()}<small>minutes</small></div></div>
                  <p className="wrapped-story-sub">That's about {totalHours} hours.</p>
                  <ListeningHourBars values={hourBuckets}/>
                  <p className="wrapped-story-sub">Most at {persona.peakLabel}</p>
                </div>
              )}

              {currentSlide === "day" && biggestDay && <div className="wrapped-story-slide">
                <h2 className="wrapped-story-title">The day you played the most</h2>
                <h3 className="wrapped-persona">{new Date(`${biggestDay[0]}T00:00:00`).toLocaleDateString(undefined, { month: "long", day: "numeric" })}</h3>
                <WrappedCalendar stats={stats} period={wrappedPeriod}/>
                <div className="wrapped-summary-stats"><div><small>Minutes that day</small><strong>{Math.round(biggestDay[1] / 60000 * storyCountFraction)}</strong></div><div><small>Days with music</small><strong>{stats.active_days}</strong></div><div><small>Days in a row</small><strong>{stats.longest_streak_days}</strong></div></div>
              </div>}

              {currentSlide === "clock" && (
                <div className="wrapped-story-slide">
                  <h2 className="wrapped-story-title">You listened most around</h2>
                  <div className="wrapped-clock-face" aria-label={`Peak listening at ${persona.peakLabel}`}>
                    {hourBuckets.map((value,hour) => <span key={hour} className={hour === persona.peakHour ? "peak" : ""} style={{"--hour":hour,"--strength":value / maxHour} as React.CSSProperties}/>)}
                    <strong>{persona.peakLabel}</strong>
                  </div>
                  <h3 className="wrapped-persona">{persona.archetype}</h3>
                  <p className="wrapped-story-sub">{persona.subtitle}</p>
                </div>
              )}

              {currentSlide === "genres" && <div className="wrapped-story-slide">
                <span className="detail-kind">Your sound</span>
                <h2 className="wrapped-story-title">The genres you returned to</h2>
                <div className="wrapped-genre-list">{storyGenres.map(([genre, duration]) => <div className="portrait-meter" key={genre}><div><span>{genre}</span><strong>{Math.round(duration / 60_000)} min</strong></div><div className="podium-bar-track"><div className="podium-bar-fill" style={{width:`${100 * duration / Math.max(1, storyGenres[0][1])}%`}}/></div></div>)}</div>
              </div>}

              {currentSlide === "song" && topTrack && (
                <div className="wrapped-story-slide">
                  <h2 className="wrapped-story-title">The song you played most</h2>
                  <div className="wrapped-song-turn"><div className="wrapped-song-front">#1</div><CoverArt
                    src={topTrack.track.thumbnail_url}
                    title={topTrack.track.title}
                    className="wrapped-story-art"
                    sizePx={544}
                  /></div>
                  <h2 className="wrapped-story-reveal">{topTrack.track.title}</h2>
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

              {currentSlide === "artist" && (
                <div className="wrapped-story-slide">
                  <h2 className="wrapped-story-title">The artist you played most</h2>
                  {topArtist && (
                    <CoverArt
                      src={topArtistPhoto ?? topArtist.thumbnail_url}
                      title={topArtist.artist}
                      className="wrapped-story-art round"
                      round
                      artistFallback
                      sizePx={420}
                    />
                  )}
                  <h2 className="wrapped-story-reveal">{topArtist?.artist ?? "Your Favorites"}</h2>
                  {topArtist && <p className="wrapped-story-sub">{topArtist.play_count} plays · {Math.round(topArtist.total_heard_ms / 60_000)} minutes</p>}
                </div>
              )}

              {currentSlide === "artists" && <div className="wrapped-story-slide">
                <h2 className="wrapped-story-title">Your top artists</h2>
                <div className="wrapped-story-list">{stats.top_artists.slice(0, 5).map((a, i) => <div key={a.artist} className="wrapped-story-line"><span>{i + 1}</span><CoverArt src={artistItems[a.artist]?.thumbnail_url ?? a.thumbnail_url} title={a.artist} sizePx={128} round artistFallback/><div className="wrapped-rank-text"><strong>{a.artist}</strong><em>{a.play_count} plays · {Math.round(a.total_heard_ms / 60000)} min</em></div></div>)}</div>
              </div>}
              {currentSlide === "songs" && <div className="wrapped-story-slide">
                <h2 className="wrapped-story-title">More songs you kept playing</h2>
                <div className="wrapped-story-list">{stats.top_tracks.slice(1, 5).map((entry, i) => <div key={entry.track.id} className="wrapped-story-line"><span>{i + 2}</span><CoverArt src={entry.track.thumbnail_url} title={entry.track.title} sizePx={128}/><div className="wrapped-rank-text"><strong>{entry.track.title}</strong><em>{entry.track.artist} / {entry.play_count} plays</em></div></div>)}</div>
              </div>}
              {currentSlide === "albums" && <div className="wrapped-story-slide">
                <h2 className="wrapped-story-title">Your top albums</h2>
                <div className="wrapped-story-list">{stats.top_albums.slice(0, 5).map((entry, i) => <div key={`${entry.title}-${i}`} className="wrapped-story-line"><span>{i + 1}</span><CoverArt src={entry.thumbnail_url} title={entry.title} sizePx={128}/><div className="wrapped-rank-text"><strong>{entry.title}</strong><em>{entry.play_count} plays</em></div></div>)}</div>
              </div>}
              {currentSlide === "summary" && (
                <div className="wrapped-story-slide">
                  <h2 className="wrapped-story-title">Your {daysLabel} {wrapped ? "Wrapped" : "Replay"}</h2>
                  <div className="wrapped-summary-collage">
                    <div className="wrapped-summary-artist"><CoverArt src={topArtistPhoto ?? topArtist?.thumbnail_url ?? heroArt} title={topArtist?.artist ?? "Top artist"} sizePx={420}/>{topArtist && <div><small>Top artist</small><strong>{topArtist.artist}</strong></div>}</div>
                    <div className="wrapped-summary-covers">{stats.top_tracks.slice(0,4).map(entry => <CoverArt key={entry.track.id} src={entry.track.thumbnail_url} title={entry.track.title} sizePx={240}/>)}</div>
                  </div>
                  <div className="wrapped-summary-lists"><div><strong>Top artists</strong>{stats.top_artists.slice(0,5).map((entry,i)=><span key={entry.artist}>{i+1}. {entry.artist}</span>)}</div><div><strong>Top songs</strong>{stats.top_tracks.slice(0,5).map((entry,i)=><span key={entry.track.id}>{i+1}. {entry.track.title}</span>)}</div></div>
                  <div className="wrapped-summary-stats"><div><small>Minutes</small><strong>{totalMinutes.toLocaleString()}</strong></div><div><small>Listener</small><strong>{persona.archetype}</strong></div>{storyGenres[0] && <div><small>Top genre</small><strong>{storyGenres[0][0]}</strong></div>}</div>
                  <div className="wrapped-summary-actions">
                    <button
                      type="button"
                      className="pill-btn primary"
                      onClick={() => exportWrappedPosterPng(stats, daysLabel, persona.archetype)}
                    >
                      <Download size={14} />
                      <span>Save poster</span>
                    </button>
                    {tracksOnly.length > 0 && (
                      <>
                        <button
                          type="button"
                          className="pill-btn"
                          onClick={() => onPlayList(tracksOnly, 0)}
                        >
                          <Play size={14} fill="currentColor" />
                          <span>Play</span>
                        </button>
                        <button
                          type="button"
                          className="pill-btn"
                          onClick={() => {
                            const shuffled = [...tracksOnly];
                            for (let i = shuffled.length - 1; i > 0; i--) {
                              const j = Math.floor(Math.random() * (i + 1));
                              [shuffled[i], shuffled[j]] = [shuffled[j], shuffled[i]];
                            }
                            onPlayList(shuffled, 0);
                          }}
                        >
                          Shuffle
                        </button>
                      </>
                    )}
                    <button type="button" className="pill-btn" onClick={() => { setStoryPaused(false); setSlideIdx(0); }}>
                      Replay
                    </button>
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
        </div>, document.body
      )}
      </>}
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
      <PageHeader title="Offline & Local" description={section === "downloads"
              ? `${downloads.length} offline downloads · ${dlMb.toFixed(1)} MB stored`
              : `${localLibrary.tracks.length} local library tracks across ${localLibrary.folders.length} folders · ${(localMb / 1024 >= 1 ? `${(localMb / 1024).toFixed(2)} GB` : `${localMb.toFixed(1)} MB`)}`} tabs={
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
        } actions={<>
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
        </>}/>

      {section === "downloads" ? (
        downloads.length === 0 ? (
          <EmptyState icon={<Disc3 size={29}/>} title="Music for offline listening" description="Download songs or playlists to take your music anywhere."/>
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
            <EmptyState icon={<HardDrive size={29}/>} title="Your local music library" description="Add a music folder to browse and play your local FLAC, ALAC, WAV, AIFF and MP3 files." action={<button type="button" className="pill-btn primary" disabled={scanning} onClick={handleAddFolder}><FolderPlus size={15}/> Add folder</button>}/>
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
  onOpenTrackAlbum: (track: Track) => void;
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
  onOpenTrackAlbum,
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
          spellCheck={false}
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
                    onOpen={() => onOpenTrackAlbum(t)}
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
                  onClick={() => onOpenTrackAlbum(bundle.top_track!)}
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
                    onOpen={() => onOpenTrackAlbum(bundle.songs[idx])}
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
                onOpen={() => onOpenTrackAlbum(bundle.songs[idx])}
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
                  onOpen={() => onOpenTrackAlbum(bundle.songs[idx])}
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
                onOpen={() => onOpenTrackAlbum(bundle.videos![idx])}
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

function ListeningPortrait({stats, failed, onOpenArtist, artistItems, onPlayCollection}: {
  stats: ReplayStats | null; failed: boolean; onOpenArtist: (name: string, id?: string | null) => void;
  artistItems: Record<string, ShelfItem>; onPlayCollection: (item: ShelfItem) => void;
}) {
  if (failed) return <div className="release-empty"><h3>Couldn't load listening history</h3><p>Open Your listening again to retry.</p></div>;
  if (!stats) return <div className="release-empty">Loading your listening profile...</div>;
  const total = stats.total_plays;
  const h = stats.habits;
  const ratio = (count: number, all: number) => all ? count / all : 0;
  const habits = [
    { name: "First-time songs", value: ratio(h.first_listens, total) },
    { name: "Songs played five or more times", value: ratio(h.repeat_plays,total) },
    { name: "Top five artists", value: ratio(h.top_artist_plays,total) },
    { name: "Weekend listening", value: ratio(h.weekend_plays,total) },
    ...(h.timed_plays ? [{ name:"Finished songs", value:ratio(h.finished_plays,h.timed_plays) },{ name:"Skipped in first 30 seconds", value:ratio(h.skipped_plays,h.timed_plays) }] : []),
  ];
  const parts = ["Night","Morning","Afternoon","Evening"].map((label,i)=>({label, value:ratio(stats.hour_buckets.slice(i*6,i*6+6).reduce((a,b)=>a+b,0),total)}));
  const traits: {name:string; strength:number; description:string}[] = [];
  const trait = (name:string,value:number|undefined,threshold:number,description:string,under=false) => {
    if(total < 30 || value === undefined || (under ? value > threshold : value < threshold)) return;
    traits.push({name,strength:(under ? threshold-value : value-threshold)/threshold,description});
  };
  const pct = (value:number) => `${Math.round(value*100)}%`;
  const peakPart = [...parts].sort((a,b)=>b.value-a.value)[0];
  trait(peakPart.label === "Night" ? "Night owl" : `${peakPart.label} listener`,peakPart.value,.4,`${pct(peakPart.value)} of your plays are in the ${peakPart.label.toLowerCase()}.`);
  trait("Explorer",habits[0].value,.45,`${pct(habits[0].value)} of plays are first listens.`);
  trait("Comfort listener",habits[0].value,.15,`${pct(habits[0].value)} of plays are first listens.`,true);
  trait("Devoted",habits[2].value,.5,`${pct(habits[2].value)} of plays go to your top five artists.`);
  trait("All over the map",ratio(stats.unique_artists,total),.4,`${stats.unique_artists} artists across ${total} plays.`);
  trait("On repeat",habits[1].value,.35,`${pct(habits[1].value)} of plays go to songs you've played at least five times.`);
  trait("Quick to skip",h.timed_plays ? ratio(h.skipped_plays,h.timed_plays) : undefined,.35,`${pct(ratio(h.skipped_plays,h.timed_plays))} skipped in the first 30 seconds.`);
  trait("Hears songs out",h.timed_plays ? ratio(h.finished_plays,h.timed_plays) : undefined,.7,`${pct(ratio(h.finished_plays,h.timed_plays))} heard to the end.`);
  trait("Weekend listener",habits[3].value,.45,`${pct(habits[3].value)} of plays fall on weekends.`);
  const energy = stats.engine?.sound_energy_percent;
  const minor = stats.engine?.sound_minor_percent;
  trait("Loud and busy",energy == null ? undefined : energy/100,.62,"The songs you let play are high in energy.");
  trait("Quiet and sparse",energy == null ? undefined : energy/100,.38,"The songs you let play are low in energy.",true);
  trait("Minor keys",energy == null || minor == null ? undefined : minor/100,.6,`${minor ?? 0}% of what you play is in a minor key.`);
  traits.sort((a,b)=>b.strength-a.strength);
  return <div className="listening-portrait">
    <section className="portrait-hero"><div className="detail-kind">Last 90 days</div><h2>{traits[0]?.name || "Your listening portrait"}</h2><p>{total < 30 ? `Your profile develops after 30 plays. ${total} so far.` : traits[0]?.description ?? "Built from the listening history available on your devices."}</p><div className="portrait-traits">{traits.map((entry)=><span className="quality-pill" key={entry.name} title={entry.description}>{entry.name}</span>)}</div></section>
    <div className="stat-grid stat-grid-4 portrait-stat-grid">{[
      [String(total),"Plays","accent-rose"],
      [String(stats.unique_tracks),"Songs","accent-sky"],
      [String(stats.unique_artists),"Artists","accent-lilac"],
      [`${stats.active_days} / 90`,"Days with music","accent-mint"],
      [String(h.sessions),"Sessions","accent-sky"],
      [`${h.sessions ? Math.round(h.measured_listening_ms/h.sessions/60000) : 0} min`,"Avg session","accent-lilac"],
      [`${(h.measured_listening_ms/3_600_000).toFixed(1)} h`,"Measured time","accent-mint"],
      [`${stats.longest_streak_days} days`,"Longest streak","accent-rose"],
    ].map(([value,label,tone])=><div key={label} className={`stat-card portrait-stat-card ${tone}`}><div className="stat-label">{label}</div><div className="stat-value">{value}</div></div>)}</div>
    <div className="portrait-panels"><section className="together-card portrait-plane"><h2>Listening habits</h2>{habits.map((item)=><div key={item.name} className="portrait-meter"><div><span>{item.name}</span><strong>{Math.round(item.value*100)}%</strong></div><div className="podium-bar-track"><div className="podium-bar-fill is-mint" style={{width:`${item.value*100}%`}}/></div></div>)}</section><section className="together-card portrait-plane"><h2>When you listen</h2><ListeningHourBars values={stats.hour_buckets} unit="plays"/>{parts.map((item)=><div key={item.label} className="portrait-meter"><div><span>{item.label}</span><strong>{Math.round(item.value*100)}%</strong></div><div className="podium-bar-track"><div className="podium-bar-fill is-sky" style={{width:`${item.value*100}%`}}/></div></div>)}</section></div>
    {stats.engine && <div className={`portrait-panels${stats.engine.analyzed_songs > 0 ? "" : " is-single"}`}>
      <section className="together-card portrait-plane"><h2>Recommendation engine</h2><p className="settings-desc">How Sonora learns from what you play, finish and skip on this device.</p>
        <div className="portrait-engine-number"><strong>{stats.engine.learned_plays}</strong><span>Listening outcomes learned</span></div>
        <div className="portrait-shift"><span>Artists in your history</span><strong>{h.known_artists}</strong></div>
        <div className="portrait-meter"><div><span>Discovery in AutoPlay</span><strong>{stats.engine.discovery_percent}%</strong></div><div className="podium-bar-track"><div className="podium-bar-fill is-lilac" style={{width:`${stats.engine.discovery_percent}%`}}/></div></div>
        {stats.engine.learned_plays > 0 && <p className="settings-desc">New artist completion {stats.engine.new_artist_completion_percent}% · Familiar artist completion {stats.engine.known_artist_completion_percent}%</p>}
        {stats.engine.weight_shifts.map((shift)=><div className="portrait-shift" key={shift.feature}><span>{shift.feature}</span><strong>{shift.change_percent > 0 ? "+" : ""}{shift.change_percent}%</strong></div>)}
      </section>
      {stats.engine.analyzed_songs > 0 && <section className="together-card portrait-plane"><h2>Your sound</h2><p className="settings-desc">{stats.engine.analyzed_songs} songs with acoustic measurements in this period.</p>
        {stats.engine.sound_energy_percent != null && <div className="portrait-meter"><div><span>Energy</span><strong>{stats.engine.sound_energy_percent}%</strong></div><div className="podium-bar-track"><div className="podium-bar-fill is-rose" style={{width:`${stats.engine.sound_energy_percent}%`}}/></div></div>}
        {stats.engine.sound_bpm != null && <div className="portrait-shift"><span>Typical tempo</span><strong>{stats.engine.sound_bpm} BPM</strong></div>}
        {stats.engine.sound_minor_percent != null && <div className="portrait-shift"><span>Minor keys</span><strong>{stats.engine.sound_minor_percent}%</strong></div>}
      </section>}
    </div>}
    <ShelfSection title="Your top artists">{stats.top_artists.slice(0,5).map((artist)=><ShelfCard key={artist.artist} title={artist.artist} subtitle={`${artist.play_count} plays`} coverUrl={artistItems[artist.artist]?.thumbnail_url ?? artist.thumbnail_url} round artistFallback onOpen={()=>onOpenArtist(artist.artist,artistItems[artist.artist]?.browse_id ?? artist.artist_id)} onPlay={()=>playReplayArtist(artist,artistItems,onPlayCollection)}/>)}</ShelfSection>
  </div>;
}
