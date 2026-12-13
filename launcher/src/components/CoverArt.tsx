import React, { useEffect, useState } from "react";
import { Disc3, User } from "lucide-react";

export function upgradeThumbUrl(raw?: string | null, px = 544): string | null {
  if (!raw || !raw.trim()) return null;
  const trimmed = raw.trim();
  if (trimmed.includes("googleusercontent.com") || trimmed.includes("yt3.ggpht.com")) {
    const eq = trimmed.lastIndexOf("=");
    if (eq > 0) {
      const suffix = trimmed.slice(eq + 1);
      if (suffix.startsWith("w") || suffix.startsWith("s")) {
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
  collageUrls?: string[];
  title?: string | null;
  className?: string;
  round?: boolean;
  artistFallback?: boolean;
  sizePx?: number;
}> = ({
  src,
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

  const upgraded = upgradeThumbUrl(src, sizePx);
  const [activeSrc, setActiveSrc] = useState<string | null>(upgraded);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setActiveSrc(upgradeThumbUrl(src, sizePx));
    setFailed(false);
  }, [src, sizePx]);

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
        onError={() => {
          if (activeSrc.endsWith("/maxresdefault.jpg")) {
            setActiveSrc(activeSrc.replace("/maxresdefault.jpg", "/sddefault.jpg"));
          } else if (activeSrc.endsWith("/sddefault.jpg")) {
            setActiveSrc(activeSrc.replace("/sddefault.jpg", "/hqdefault.jpg"));
          } else {
            setFailed(true);
          }
        }}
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
