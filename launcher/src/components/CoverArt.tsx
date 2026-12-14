import React, { useEffect, useState } from "react";
import { Disc3, User } from "lucide-react";
import { api } from "../api";

const resolvedCoverCache = new Map<string, string>();
const deadCoverUrls = new Set<string>();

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
    // Stay strictly on hqdefault/sddefault unless caller provided maxres, eliminating 404 hops/flicker
    if (base.endsWith("/default.jpg") || base.endsWith("/mqdefault.jpg")) {
      return `${base.slice(0, base.lastIndexOf("/")) }/hqdefault.jpg`;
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

  const cacheKey = `${src ?? ""}::${videoId ?? ""}::${sizePx}`;
  const candidateInitial =
    resolvedCoverCache.get(cacheKey) ?? upgradeThumbUrl(src, sizePx) ?? ytFallbackFromId(videoId);
  const initialSrc =
    candidateInitial && !deadCoverUrls.has(candidateInitial) ? candidateInitial : ytFallbackFromId(videoId);
  const [activeSrc, setActiveSrc] = useState<string | null>(initialSrc);
  const [loaded, setLoaded] = useState<boolean>(
    Boolean(initialSrc && resolvedCoverCache.get(cacheKey) === initialSrc)
  );
  const [itunesTried, setItunesTried] = useState(false);
  const [failed, setFailed] = useState(false);

  const tryNextOrItunes = (current: string | null) => {
    if (current) deadCoverUrls.add(current);
    const rawTrimmed = src?.trim() || null;
    if (rawTrimmed && current !== rawTrimmed && !deadCoverUrls.has(rawTrimmed)) {
      setLoaded(false);
      setActiveSrc(rawTrimmed);
      return;
    }
    const yt = ytFallbackFromId(videoId);
    if (yt && current !== yt && !deadCoverUrls.has(yt)) {
      setLoaded(false);
      setActiveSrc(yt);
      return;
    }
    if (!itunesTried && title?.trim() && fallbackArtist?.trim() && !artistFallback) {
      setItunesTried(true);
      api
        .resolveFallbackCover(title.trim(), fallbackArtist.trim())
        .then((url) => {
          if (url && !deadCoverUrls.has(url)) {
            resolvedCoverCache.set(cacheKey, url);
            setLoaded(false);
            setActiveSrc(url);
          } else {
            setFailed(true);
          }
        })
        .catch(() => setFailed(true));
      return;
    }
    setFailed(true);
  };

  useEffect(() => {
    let cancelled = false;
    const cached = resolvedCoverCache.get(cacheKey);
    const rawTrimmed = src?.trim() || null;
    const upgraded = upgradeThumbUrl(rawTrimmed, sizePx);
    const rawCand = cached ?? (upgraded && !deadCoverUrls.has(upgraded) ? upgraded : rawTrimmed) ?? ytFallbackFromId(videoId);
    const next = rawCand && !deadCoverUrls.has(rawCand) ? rawCand : ytFallbackFromId(videoId);
    setActiveSrc(next);
    setLoaded(Boolean(next && cached === next));
    setItunesTried(false);
    setFailed(false);

    // Replace raw YouTube video frames (`i.ytimg.com`) on songs only when we have a verified artist + title match,
    // while strictly preserving YouTube Music's own `googleusercontent.com` catalogue art.
    const isVideoFrame = Boolean(next && next.includes("i.ytimg.com/vi/"));
    if ((!next || isVideoFrame) && title?.trim() && fallbackArtist?.trim() && !artistFallback && !round) {
      setItunesTried(true);
      api
        .resolveFallbackCover(title.trim(), fallbackArtist.trim())
        .then((url) => {
          if (cancelled) return;
          if (url && !deadCoverUrls.has(url)) {
            resolvedCoverCache.set(cacheKey, url);
            setActiveSrc(url);
          } else if (!next) {
            setFailed(true);
          }
        })
        .catch(() => {
          if (!cancelled && !next) setFailed(true);
        });
    }
    return () => {
      cancelled = true;
    };
  }, [cacheKey, src, videoId, title, fallbackArtist, artistFallback, round, sizePx]);

  const cls = `${className}${round ? " round" : ""}`;

  // 2x2 Mix / Playlist Collage only when no dedicated playlist cover exists
  if (!round && !src?.trim() && validCollage.length >= 4) {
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
        className={`${cls} cover-reveal${loaded ? " is-loaded" : ""}`}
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
            return;
          }
          resolvedCoverCache.set(cacheKey, activeSrc);
          setLoaded(true);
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
