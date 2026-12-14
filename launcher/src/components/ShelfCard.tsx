import React from "react";
import { Play } from "lucide-react";
import { CoverArt } from "./CoverArt";

export interface ShelfCardProps {
  title: string;
  subtitle?: string | null;
  coverUrl?: string | null;
  collageUrls?: string[];
  videoId?: string | null;
  fallbackArtist?: string | null;
  round?: boolean;
  artistFallback?: boolean;
  sizePx?: number;
  className?: string;
  onOpen: () => void;
  onPlay?: () => void;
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
  sizePx = 480,
  className = "",
  onOpen,
  onPlay,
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
