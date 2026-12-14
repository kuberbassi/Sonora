import React from "react";
import { Play } from "lucide-react";
import { CoverArt } from "./CoverArt";

export interface EditorialMixBadge {
  badge?: string;
  paletteIndex: number;
}

const EDITORIAL_MIX_THEMES = [
  "linear-gradient(145deg, rgba(24, 58, 108, 0.88) 0%, rgba(12, 20, 38, 0.94) 100%)",
  "linear-gradient(145deg, rgba(16, 76, 78, 0.88) 0%, rgba(10, 26, 30, 0.94) 100%)",
  "linear-gradient(145deg, rgba(104, 48, 30, 0.88) 0%, rgba(28, 14, 12, 0.94) 100%)",
  "linear-gradient(145deg, rgba(32, 74, 52, 0.88) 0%, rgba(12, 24, 18, 0.94) 100%)",
  "linear-gradient(145deg, rgba(86, 32, 54, 0.88) 0%, rgba(24, 12, 18, 0.94) 100%)",
  "linear-gradient(145deg, rgba(44, 56, 86, 0.88) 0%, rgba(14, 18, 28, 0.94) 100%)",
];

export interface ShelfCardProps {
  title: string;
  subtitle?: string | null;
  coverUrl?: string | null;
  collageUrls?: string[];
  videoId?: string | null;
  fallbackArtist?: string | null;
  round?: boolean;
  artistFallback?: boolean;
  editorialMix?: EditorialMixBadge;
  sizePx?: number;
  className?: string;
  onOpen: () => void;
  onPlay?: () => void;
  cornerTools?: React.ReactNode;
  children?: React.ReactNode;
}

/**
 * Shared square/circular release, playlist, mix, and artist card.
 * Single click opens the destination page safely; hovering exposes a floating Play trigger.
 */
export const ShelfCard: React.FC<ShelfCardProps> = ({
  title,
  subtitle,
  coverUrl,
  collageUrls,
  videoId,
  fallbackArtist,
  round = false,
  artistFallback = false,
  editorialMix,
  sizePx = 480,
  className = "",
  onOpen,
  onPlay,
  cornerTools,
  children,
}) => (
  <div
    role="button"
    tabIndex={0}
    className={["shelf-card", round ? "is-artist" : "", className].filter(Boolean).join(" ")}
    onClick={onOpen}
    onKeyDown={(e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        onOpen();
      }
    }}
  >
    <div className="shelf-art-wrap">
      {editorialMix ? (
        <div
          className="shelf-art editorial-mix-tile"
          style={{
            background:
              EDITORIAL_MIX_THEMES[Math.abs(editorialMix.paletteIndex) % EDITORIAL_MIX_THEMES.length],
          }}
        >
          {coverUrl && (
            <img
              src={coverUrl}
              alt=""
              loading="lazy"
              className="editorial-mix-bg"
            />
          )}
          <div className="editorial-mix-scrim" />
          <div className="editorial-mix-content">
            <span className="editorial-mix-badge">{editorialMix.badge || "Sonora Mix"}</span>
            <span className="editorial-mix-label">{title}</span>
          </div>
        </div>
      ) : (
        <CoverArt
          src={coverUrl}
          collageUrls={collageUrls}
          videoId={videoId}
          fallbackArtist={fallbackArtist}
          title={title}
          round={round}
          artistFallback={artistFallback}
          sizePx={sizePx}
        />
      )}
      {cornerTools && (
        <div className="shelf-corner-tools" onClick={(e) => e.stopPropagation()}>
          {cornerTools}
        </div>
      )}
      {onPlay && (
        <button
          type="button"
          className="shelf-card-play"
          aria-label={`Play ${title}`}
          onClick={(e) => {
            e.stopPropagation();
            onPlay();
          }}
        >
          <Play size={18} fill="currentColor" style={{ marginLeft: 2 }} />
        </button>
      )}
    </div>
    <div className="shelf-title">{title}</div>
    {subtitle !== undefined && <div className="shelf-sub">{subtitle ?? ""}</div>}
    {children}
  </div>
);
