import React, { useEffect, useRef, useState } from "react";
import { Disc3, User } from "lucide-react";
import { api } from "../api";

// The verified artwork choice belongs to a recording, independent of requested image size.
const resolvedCoverCache = new Map<string, string | null>();
const coverRequests = new Map<string, Promise<string | null>>();
const deadCoverUrls = new Set<string>();
const MAX_CACHE = 1200;
const MAX_LOOKUPS = 4;
let activeLookups = 0;
const pendingLookups: Array<() => void> = [];

const visibleCoverCallbacks = new Map<Element, () => void>();
let coverObserver: IntersectionObserver | null = null;
function observeCover(node: HTMLElement, callback: () => void) {
  coverObserver ??= new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      visibleCoverCallbacks.get(entry.target)?.();
      visibleCoverCallbacks.delete(entry.target);
      coverObserver?.unobserve(entry.target);
    }
  }, { rootMargin: "120px" });
  visibleCoverCallbacks.set(node, callback);
  coverObserver.observe(node);
  return () => {
    visibleCoverCallbacks.delete(node);
    coverObserver?.unobserve(node);
    if (visibleCoverCallbacks.size === 0) { coverObserver?.disconnect(); coverObserver = null; }
  };
}

function rememberCover(key: string, url: string | null) {
  resolvedCoverCache.delete(key);
  resolvedCoverCache.set(key, url);
  if (resolvedCoverCache.size > MAX_CACHE) resolvedCoverCache.delete(resolvedCoverCache.keys().next().value!);
}

function rememberFailed(url: string) {
  deadCoverUrls.add(url);
  if (deadCoverUrls.size > MAX_CACHE) deadCoverUrls.delete(deadCoverUrls.values().next().value!);
}

function resolveCover(key: string, title: string, artist: string): Promise<string | null> {
  if (resolvedCoverCache.has(key)) return Promise.resolve(resolvedCoverCache.get(key) ?? null);
  const existing = coverRequests.get(key);
  if (existing) return existing;
  const request = new Promise<string | null>((resolve) => {
    const start = () => {
      activeLookups++;
      api.resolveFallbackCover(title, artist).then(url => {
        const usable = url && !deadCoverUrls.has(url) ? url : null;
        rememberCover(key, usable);
        resolve(usable);
      }).catch(() => resolve(null)).finally(() => {
        activeLookups--;
        coverRequests.delete(key);
        pendingLookups.shift()?.();
      });
    };
    if (activeLookups < MAX_LOOKUPS) start();
    else pendingLookups.push(start);
  });
  coverRequests.set(key, request);
  return request;
}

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
  const raw = src?.trim() || null;
  const fallback = ytFallbackFromId(videoId);
  const lookupKey = videoId?.trim() || `${title?.trim()}::${fallbackArtist?.trim()}`;
  const shouldResolve = !round && !artistFallback && (collageUrls?.length ?? 0) < 4 && Boolean(title?.trim() && fallbackArtist?.trim()) &&
    (!raw || (Boolean(videoId) && raw.includes("i.ytimg.com/vi/")));
  const [visible, setVisible] = useState(false);
  const [resolved, setResolved] = useState<{ key: string; url: string | null } | null>(null);
  const [failed, setFailed] = useState<{ key: string; urls: string[] }>({ key: lookupKey, urls: [] });
  const [loadedSrc, setLoadedSrc] = useState<string | null>(null);
  const nodeRef = useRef<HTMLElement | null>(null);
  const ref = (node: HTMLElement | null) => { nodeRef.current = node; };

  useEffect(() => {
    const node = nodeRef.current;
    if (!node || visible || !shouldResolve) return;
    return observeCover(node, () => setVisible(true));
  }, [visible, shouldResolve, lookupKey]);

  useEffect(() => {
    if (!shouldResolve || !visible) return;
    if (resolvedCoverCache.has(lookupKey)) { setResolved({ key: lookupKey, url: resolvedCoverCache.get(lookupKey) ?? null }); return; }
    let current = true;
    resolveCover(lookupKey, title!.trim(), fallbackArtist!.trim()).then(url => {
      if (current) setResolved({ key: lookupKey, url });
    });
    return () => { current = false; };
  }, [shouldResolve, visible, lookupKey, title, fallbackArtist]);

  const resolvedAvailable = resolvedCoverCache.has(lookupKey) || resolved?.key === lookupKey;
  const verified = shouldResolve ? resolvedCoverCache.get(lookupKey) ?? (resolved?.key === lookupKey ? resolved.url : null) : null;
  // Render an already-available thumbnail immediately (e.g. YouTube hqdefault) while upgrading in the background.
  const waiting = shouldResolve && !raw && !resolvedAvailable;
  const rejected = failed.key === lookupKey ? failed.urls : [];
  const sources = [upgradeThumbUrl(verified, sizePx), upgradeThumbUrl(raw, sizePx), raw, fallback];
  const activeSrc = waiting ? null : sources.find((url): url is string => Boolean(url && !deadCoverUrls.has(url) && !rejected.includes(url))) ?? null;
  const cls = `${className}${round ? " round" : ""}`;
  const validCollage = (collageUrls ?? []).map(url => upgradeThumbUrl(url, 320)).filter((url): url is string => Boolean(url));

  if (!round && !raw && validCollage.length >= 4) {
    return <div className={`${cls} cover-collage`} aria-hidden="true">{validCollage.slice(0, 4).map((url, index) => <img key={`${url}-${index}`} src={url} alt="" loading="lazy" decoding="async" className="collage-tile" />)}</div>;
  }

  if (activeSrc) {
    const markFailed = () => {
      rememberFailed(activeSrc);
      setFailed(previous => ({ key: lookupKey, urls: [...(previous.key === lookupKey ? previous.urls : []), activeSrc] }));
    };
    return <img ref={ref} key={activeSrc} className={`${cls} cover-reveal${loadedSrc === activeSrc ? " is-loaded" : ""}`} src={activeSrc} alt="" loading="lazy" decoding="async"
      onLoad={(event) => {
        const image = event.currentTarget;
        if (activeSrc.includes("i.ytimg.com") && image.naturalWidth <= 120 && image.naturalHeight <= 90) { markFailed(); return; }
        setLoadedSrc(activeSrc);
      }} onError={markFailed}/>;
  }

  return <div ref={ref} className={`${cls} cover-monogram${waiting ? " is-loading-cover" : ""}`} aria-hidden="true">
    {artistFallback || round ? <User size={18} strokeWidth={1.6}/> : title ? <span>{monogramFromTitle(title)}</span> : <Disc3 size={18} strokeWidth={1.6}/>}
  </div>;
};
