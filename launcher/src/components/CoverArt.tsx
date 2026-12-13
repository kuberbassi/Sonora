import React, { useEffect, useState } from "react";
import { Disc3, User } from "lucide-react";
import { api } from "../api";

export function upgradeThumbUrl(raw?: string | null, px = 544): string | null {
  if (!raw || !raw.trim()) return null;
  const trimmed = raw.trim();
  if (trimmed.includes("googleusercontent.com") || trimmed.includes("yt3.ggpht.com")) {
    const eq = trimmed.lastIndexOf("=");
    if (eq > 0) {
      const suffix = trimmed.slice(eq + 1);
      if (suffix.includes("-c-k-") || suffix.includes("-no-rj-mo")) {
        const dash = suffix.indexOf("-");
        if (dash > 0) {
          return `${trimmed.slice(0, eq)}=s${px}${suffix.slice(dash)}`;
        }
      } else if (suffix.startsWith("w") || suffix.startsWith("s")) {
        const prefix = trimmed.slice(0, eq);
        return suffix.includes("-p-")
          ? `${prefix}=w${px}-h${px}-p-l90-rj`
          : `${prefix}=w${px}-h${px}-l90-rj`;
      }
    }
    return trimmed;
  }
  if (trimmed.includes("i.ytimg.com/vi/")) {
    const base = trimmed.split("?")[0];
    for (const low of ["/hqdefault.jpg", "/mqdefault.jpg", "/default.jpg", "/sddefault.jpg"]) {
      if (base.endsWith(low)) {
        const stem = base.slice(0, base.length - low.length);
        return px >= 640 ? `${stem}/maxresdefault.jpg` : `${stem}/sddefault.jpg`;
      }
    }
    return base;
  }
  return trimmed;
}

function ytFallbackFromId(videoId?: string | null): string | null {
  if (!videoId || videoId.trim().length !== 11) return null;
  return `https://i.ytimg.com/vi/${videoId.trim()}/hqdefault.jpg`;
}

function monogramFromTitle(title?: string | null): string {
  const clean = (title ?? "").trim();
  if (!clean) return "S";
  const words = clean.split(/\s+/).filter(Boolean);
  if (words.length >= 2) {
    return ((words[0][0] ?? "") + (words[1][0] ?? "")).toUpperCase();
  }
  return clean.slice(0, 2).toUpperCase();
}

export const CoverArt: React.FC<{
  src?: string | null;
  videoId?: string | null;
  fallbackArtist?: string | null;
  collageUrls?: string[];
  title?: string | null;
  className?: string;
  round?: boolean;
  artistFallback?: boolean;
  sizePx?: number;
}> = ({
  src,
  videoId,
  fallbackArtist,
  collageUrls,
  title,
  className = "shelf-art",
  round = false,
  artistFallback = false,
  sizePx = 544,
}) => {
  const validCollage = (collageUrls ?? [])
    .map((u) => upgradeThumbUrl(u, 320))
    .filter((u): u is string => Boolean(u));

  const initialSrc = upgradeThumbUrl(src, sizePx) ?? ytFallbackFromId(videoId);
  const [activeSrc, setActiveSrc] = useState<string | null>(initialSrc);
  const [itunesTried, setItunesTried] = useState(false);
  const [failed, setFailed] = useState(false);

  const tryNextOrItunes = (current: string | null) => {
    if (current?.endsWith("/maxresdefault.jpg")) {
      setActiveSrc(current.replace("/maxresdefault.jpg", "/sddefault.jpg"));
      return;
    }
    if (current?.endsWith("/sddefault.jpg")) {
      setActiveSrc(current.replace("/sddefault.jpg", "/hqdefault.jpg"));
      return;
    }
    const rawTrimmed = src?.trim() || null;
    if (rawTrimmed && current && rawTrimmed !== current && !current.includes("/hqdefault.jpg")) {
      setActiveSrc(rawTrimmed);
      return;
    }
    const yt = ytFallbackFromId(videoId);
    if (yt && current !== yt && !current?.endsWith("/hqdefault.jpg")) {
      setActiveSrc(yt);
      return;
    }
    if (!itunesTried && title?.trim()) {
      setItunesTried(true);
      api
        .resolveFallbackCover(title.trim(), fallbackArtist?.trim() || "")
        .then((url) => {
          if (url) setActiveSrc(url);
          else setFailed(true);
        })
        .catch(() => setFailed(true));
      return;
    }
    setFailed(true);
  };

  useEffect(() => {
    const next = upgradeThumbUrl(src, sizePx) ?? ytFallbackFromId(videoId);
    setActiveSrc(next);
    setItunesTried(false);
    setFailed(false);
    if (!next && title?.trim() && !artistFallback) {
      setItunesTried(true);
      api
        .resolveFallbackCover(title.trim(), fallbackArtist?.trim() || "")
        .then((url) => {
          if (url) setActiveSrc(url);
          else setFailed(true);
        })
        .catch(() => setFailed(true));
    }
  }, [src, videoId, title, fallbackArtist, artistFallback, sizePx]);

  const cls = `${className}${round ? " round" : ""}`;

  // 2x2 Mix / Playlist Collage whenever 4 distinct covers exist
  if (!round && validCollage.length >= 4) {
    return (
      <div className={`${cls} cover-collage`} aria-hidden="true">
        {validCollage.slice(0, 4).map((u, idx) => (
          <img key={`${u}-${idx}`} src={u} alt="" loading="lazy" className="collage-tile" />
        ))}
      </div>
    );
  }

  if (activeSrc && !failed) {
    return (
      <img
        className={cls}
        src={activeSrc}
        alt=""
        loading="lazy"
        onLoad={(e) => {
          const img = e.currentTarget;
          // YouTube returns a 120x90 grey/black stub on HTTP 404 when a higher res variant doesn't exist
          if (
            activeSrc.includes("i.ytimg.com") &&
            img.naturalWidth <= 120 &&
            img.naturalHeight <= 90
          ) {
            tryNextOrItunes(activeSrc);
          }
        }}
        onError={() => tryNextOrItunes(activeSrc)}
      />
    );
  }

  return (
    <div className={`${cls} cover-monogram`} aria-hidden="true">
      {artistFallback || round ? (
        <User size={18} strokeWidth={1.6} />
      ) : title ? (
        <span>{monogramFromTitle(title)}</span>
      ) : (
        <Disc3 size={18} strokeWidth={1.6} />
      )}
    </div>
  );
};
