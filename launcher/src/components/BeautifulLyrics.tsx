import React, { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Check, Languages, Mic2 } from "lucide-react";
import { api } from "../api";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricLine, LyricWord, LyricsBundle } from "../types";
import { EmptyState } from "./PageChrome";

const lyricLanguages = "ar,en,fr,es,de,it,pt,ru,tr,fa,ur,hi,bn,pa,ta,te,ml,kn,mr,gu,ne,si,my,km,lo,th,vi,id,ms,tl,zh-CN,zh-TW,ja,ko,nl,sv,no,da,fi,pl,cs,sk,hu,ro,bg,hr,sr,sl,uk,be,el,he,am,sw,ha,yo,ig,so,af,ca,eu,gl,is,ga,lt,lv,et,mk,sq,az,ka,hy,kk,uz,mn,yi,la,eo".split(",");
const languageNames = new Intl.DisplayNames(["en"], {type:"language"});
const translationOptions = [
  { value: "", label: "Original lyrics" },
  { value: "romanize", label: "Pronunciation (Romanized)" },
  ...lyricLanguages.map((code) => ({ value: code, label: languageNames.of(code) || code })).sort((a, b) => a.label.localeCompare(b.label)),
];

export function LyricsTranslationPicker({ target, onChange }: { target: string; onChange: (value: string) => void }) {
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const activeLabel = translationOptions.find((o) => o.value === target)?.label ?? "Translate lyrics";

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={wrapRef} className="lyrics-lang-dropdown">
      <button
        type="button"
        className={`glass-circle-btn lyrics-lang-trigger${target ? " active" : ""}`}
        aria-label={`Translate lyrics (${activeLabel})`}
        aria-expanded={open}
        aria-haspopup="listbox"
        title={target ? `Translated: ${activeLabel}` : "Translate lyrics"}
        onClick={() => setOpen((o) => !o)}
      >
        <Languages size={17} />
      </button>
      {open && (
        <div className="lyrics-lang-menu" role="listbox" aria-label="Translation language">
          {translationOptions.map((opt) => (
            <button
              key={opt.value || "original"}
              type="button"
              role="option"
              aria-selected={target === opt.value}
              className={`lyrics-lang-option${target === opt.value ? " is-selected" : ""}`}
              onClick={() => {
                onChange(opt.value);
                try { localStorage.setItem("sonora:lyrics-translation", opt.value); } catch {}
                setOpen(false);
              }}
            >
              <span>{opt.label}</span>
              {target === opt.value && <Check size={13} />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
const translations = new Map<string, Promise<(string | null)[]>>();
function getTranslation(lines: string[], target: string) {
  const key = JSON.stringify([target, lines]);
  const cached = translations.get(key);
  if (cached) return cached;
  const pending = api.translateLyrics(lines,target).catch(error => { translations.delete(key); throw error; });
  translations.set(key,pending);
  if (translations.size > 24) translations.delete(translations.keys().next().value!);
  return pending;
}

const clamp01 = (value: number) => Math.max(0, Math.min(1, value));

// Line-only lyrics still get a continuous letter sweep over the published line span.
// Provider syllable timing takes precedence, and keeps the original spaces intact.
function lineSegments(line: LyricLine, endMs: number): LyricWord[] {
  if (line.word_synced && line.words.length) return line.words;
  const tokens = line.text.match(/\s+|[^\s]+/gu) ?? [];
  const weights = tokens.map(token => token.trim() ? Math.max(1, Array.from(token).length) : .25);
  const total = weights.reduce((sum, weight) => sum + weight, 0) || 1;
  const span = Math.max(160, endMs - line.start_ms);
  let cursor = line.start_ms;
  return tokens.map((text, index) => {
    const start = cursor;
    cursor += weights[index] / total * span;
    return { text, start_ms: start, end_ms: cursor };
  });
}

const InterludeDots = ({ progress }: { progress: number }) => <div className="interlude-row" aria-label="Instrumental interlude">{[0, 1, 2].map(index => {
  const fill = clamp01(progress * 3 - index);
  return <span key={index} className="interlude-dot" style={{opacity: .23 + fill * .77, transform: `scale(${.86 + fill * .18})`}}/>;
})}</div>;

const LyricRow = memo(function LyricRow({ line, segments, active, distance, past, clockMs, compact, translation, onSeek }: {
  line: LyricLine; segments: LyricWord[]; active: boolean; distance: number; past: boolean; clockMs: number; compact: boolean; translation?: string | null; onSeek: (ms: number) => void;
}) {
  const dist = Math.min(6, Math.abs(distance));
  const depth = active ? 0 : dist;
  return <button type="button" data-active={active ? "true" : undefined} className={`${compact ? "lyric-line" : "full-lyric-line"}${active ? " active" : ""}${past ? " past" : ""}`} dir="auto"
    style={{ "--lyric-depth": depth, "--lyric-opacity": active ? 1 : Math.max(.25, .82 - .095 * dist - (past ? .08 : 0)) } as React.CSSProperties}
    onClick={() => onSeek(line.start_ms)}>
    {active && segments.length > 0 ? <span className="karaoke-line">{segments.map((segment, index) => {
      const progress = clamp01((clockMs - segment.start_ms) / Math.max(40, segment.end_ms - segment.start_ms));
      return <span key={index} className={`karaoke-word${progress > 0 && progress < 1 ? " singing" : progress >= 1 ? " sung" : ""}`} style={{"--fill":`${progress*100}%`} as React.CSSProperties}>{segment.text}</span>;
    })}</span> : line.text || "\u00b7 \u00b7 \u00b7"}
    {translation && <span className="lyric-translation" dir="auto">{translation}</span>}
  </button>;
});

export const BeautifulLyrics: React.FC<{
  trackKey?: string;
  durationMs?: number;
  lyrics: LyricsBundle | null;
  loading: boolean;
  clockReady: boolean;
  engine: SonoraAudioEngine | null;
  nativeActive?: boolean;
  playbackRate?: number;
  playing: boolean;
  fallbackMs: number;
  compact?: boolean;
  translationTarget?: string;
  onSeekMs: (ms: number) => void;
}> = ({ trackKey, durationMs, lyrics, loading, clockReady, engine, nativeActive = false, playbackRate = 1, playing, fallbackMs, compact = false, translationTarget, onSeekMs }) => {
  const [clockMs, setClockMs] = useState(clockReady ? fallbackMs : 0);
  const [following, setFollowing] = useState(true);
  const anchor = useRef({ ms: clockReady ? fallbackMs : 0, wall: performance.now(), advancing: false });
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const resumeTimer = useRef<number | undefined>(undefined);
  const lastTrackKeyRef = useRef<string | undefined>(trackKey);
  const seekRef = useRef(onSeekMs);
  seekRef.current = onSeekMs;

  useEffect(() => {
    const safeMs = clockReady ? Math.max(0, fallbackMs) : 0;
    anchor.current = { ms: safeMs, wall: performance.now(), advancing: clockReady && playing };
    setClockMs(safeMs);
  }, [fallbackMs, playing, playbackRate, clockReady]);

  const synced = useMemo(() => [...(lyrics?.synced_lines ?? [])].sort((a,b) => a.start_ms - b.start_ms), [lyrics]);
  const [localTarget, setTarget] = useState(() => {
    try {
      // Default to original provider script so desktop and Android stay consistent
      // unless the user explicitly enables Romanization or translation.
      return localStorage.getItem("sonora:lyrics-translation") ?? "";
    } catch {
      return "";
    }
  });
  const target = translationTarget ?? localTarget;
  const [translated, setTranslated] = useState<(string | null)[]>([]);
  const [translationStatus, setTranslationStatus] = useState<"idle" | "loading" | "error">("idle");
  const plainLines = useMemo(() => {
    if (!lyrics?.plain_lyrics) return [];
    const out: string[] = [];
    let prevBlank = false;
    for (const raw of lyrics.plain_lyrics.replace(/\r\n?/g, "\n").split("\n")) {
      const cleaned = raw.replace(/\[\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?\]/g, "").replace(/\s+/g, " ").trim();
      if (!cleaned) {
        if (!prevBlank && out.length > 0) out.push("");
        prevBlank = true;
      } else {
        out.push(cleaned);
        prevBlank = false;
      }
    }
    while (out.length > 0 && out[out.length - 1] === "") out.pop();
    return out;
  }, [lyrics?.plain_lyrics]);
  const sourceLines = useMemo(() => synced.length ? synced.map(line=>line.text) : plainLines, [synced, plainLines]);
  useEffect(() => {
    let current = true;
    setTranslated([]);
    if (!target || !sourceLines.length) { setTranslationStatus("idle"); return; }
    // When Romanize is on by default, only call the API if lines contain non-Latin scripts.
    if (target === "romanize" && !sourceLines.some((line) => /[^\u0000-\u024F\s\d\p{P}\p{S}]/u.test(line))) {
      setTranslationStatus("idle");
      return;
    }
    setTranslationStatus("loading");
    getTranslation(sourceLines,target).then(lines => {
      if (current) { setTranslated(lines); setTranslationStatus("idle"); }
    }).catch(()=>{ if (current) setTranslationStatus("error"); });
    return () => { current = false; };
  }, [sourceLines, target]);
  const translationControl = (translationTarget === undefined || translationStatus === "loading") && <div className="lyrics-translation-control">
    {translationTarget === undefined && <LyricsTranslationPicker target={target} onChange={setTarget}/>}
    {translationStatus === "loading" && <span role="status">Translating</span>}
  </div>;
  const prepared = useMemo(() => synced.map((line, i) => {
    const nextStart = synced[i + 1]?.start_ms;
    const end = Math.min(line.end_ms > line.start_ms ? line.end_ms : nextStart ?? line.start_ms + 1200, nextStart ?? Infinity);
    return { line, end, segments: lineSegments(line, end), gap: nextStart === undefined ? 0 : Math.max(0, nextStart - end) };
  }), [synced]);

  useEffect(() => {
    if (!clockReady || !playing || loading || prepared.length === 0) return;
    let frame = 0;
    let lastIndex = -2;
    let lastInterlude = false;
    let lastDotUpdate = 0;
    let activeRow: Element | null = null;
    let words: HTMLElement[] = [];
    const tick = (now: number) => {
      frame = 0;
      if (document.hidden) return;
      frame = requestAnimationFrame(tick);
      const nativePosition = anchor.current.ms + (anchor.current.advancing ? Math.min(320, Math.max(0, now - anchor.current.wall)) * playbackRate : 0);
      const position = nativeActive || !engine ? nativePosition : engine.getPreciseTimeMs();
      if (!Number.isFinite(position)) return;
      let low = 0, high = prepared.length;
      while (low < high) {
        const middle = (low + high) >>> 1;
        if (prepared[middle].line.start_ms <= position) low = middle + 1;
        else high = middle;
      }
      const index = low - 1;
      const current = prepared[index];
      const interlude = Boolean(current && current.gap > 4500 && position > current.end && position < prepared[index + 1]?.line.start_ms);
      if (index !== lastIndex || interlude !== lastInterlude) {
        lastIndex = index;
        lastInterlude = interlude;
        setClockMs(position);
        activeRow = null;
        return;
      }
      if (index < 0 || interlude) {
        if (now - lastDotUpdate >= 50) { lastDotUpdate = now; setClockMs(position); }
        return;
      }
      // Only the active line needs a per-frame update. Painting its word fills
      // directly keeps the rest of the lyric list out of the React render loop.
      const row = scrollRef.current?.querySelector('[data-active="true"]') ?? null;
      if (row !== activeRow) {
        activeRow = row;
        words = Array.from(row?.querySelectorAll<HTMLElement>(".karaoke-word") ?? []);
      }
      current.segments.forEach((word, i) => {
        const span = words[i];
        if (!span) return;
        const progress = clamp01((position - word.start_ms) / Math.max(40, word.end_ms - word.start_ms));
        const fill = `${progress * 100}%`;
        if (span.style.getPropertyValue("--fill") !== fill) span.style.setProperty("--fill", fill);
        span.classList.toggle("singing", progress > 0 && progress < 1);
        span.classList.toggle("sung", progress >= 1);
      });
    };
    const onVisibility = () => {
      if (!document.hidden && !frame) frame = requestAnimationFrame(tick);
    };
    document.addEventListener("visibilitychange", onVisibility);
    if (!document.hidden) frame = requestAnimationFrame(tick);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      if (frame) cancelAnimationFrame(frame);
    };
  }, [playing, loading, prepared, engine, nativeActive, playbackRate, clockReady]);

  const lastPreparedEnd = prepared.length > 0 ? Math.max(prepared[prepared.length - 1].end, prepared[prepared.length - 1].line.start_ms + 80) : 0;
  const atTrackEnd = Boolean(prepared.length > 0 && ((durationMs && durationMs > 0 && clockMs >= durationMs) || clockMs > lastPreparedEnd + 2000));
  let lo = 0, hi = synced.length;
  while (lo < hi) { const middle = (lo + hi) >>> 1; if (synced[middle].start_ms <= clockMs) lo = middle + 1; else hi = middle; }
  const activeIndex = atTrackEnd ? -1 : lo - 1;
  const activeLine = activeIndex >= 0 ? prepared[activeIndex] : undefined;
  const intro = !atTrackEnd && activeIndex < 0 && prepared.length > 0 && clockMs < prepared[0].line.start_ms && prepared[0].line.start_ms > 4500;
  const interlude = Boolean(activeLine && activeLine.gap > 4500 && clockMs > activeLine.end && clockMs < synced[activeIndex+1]?.start_ms);

  const seek = useCallback((ms: number) => {
    window.clearTimeout(resumeTimer.current);
    anchor.current = { ms, wall: performance.now(), advancing: false };
    setClockMs(ms);
    setFollowing(true);
    seekRef.current(ms);
  }, []);
  const manualScroll = useCallback(() => {
    setFollowing(false);
    window.clearTimeout(resumeTimer.current);
    resumeTimer.current = window.setTimeout(() => setFollowing(true), 3600);
  }, []);
  useEffect(() => {
    const trackChanged = lastTrackKeyRef.current !== trackKey;
    lastTrackKeyRef.current = trackKey;
    setFollowing(true);
    const startMs = trackChanged ? 0 : (clockReady ? Math.max(0, fallbackMs) : 0);
    anchor.current = { ms: startMs, wall: performance.now(), advancing: false };
    setClockMs(startMs);
    if (trackChanged || startMs === 0) {
      if (scrollRef.current) scrollRef.current.scrollTo({ top: 0, behavior: "auto" });
    }
    return () => window.clearTimeout(resumeTimer.current);
  }, [trackKey, lyrics]);
  useEffect(() => {
    if (!following) return;
    const scroller = scrollRef.current;
    if (!scroller) return;
    const follow = () => {
      const target = scroller.querySelector<HTMLElement>('[data-active="true"]');
      if (!target) return;
      const top = target.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
      const y = scroller.scrollTop + top - (scroller.clientHeight - target.clientHeight) * .42;
      const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.dataset.reduceMotion === "true";
      scroller.scrollTo({ top: y, behavior: reduced ? "auto" : "smooth" });
    };
    follow();
    const observer = new ResizeObserver(follow);
    observer.observe(scroller);
    return () => observer.disconnect();
  }, [following, activeIndex, intro, interlude, lyrics, loading]);

  if (loading) return <EmptyState compact={compact} icon={<Mic2 size={24}/>} title="Finding lyrics" description="Looking for synced lyrics."/>;
  if (lyrics?.instrumental) return <EmptyState compact={compact} icon={<Mic2 size={24}/>} title="Instrumental track" description="Enjoy the music."/>;
  if (!prepared.length) {
    if (lyrics?.plain_lyrics) return <div className="lyrics-view">{translationControl}<div className="lyrics-plain-shell">{sourceLines.map((line,index)=><div key={index} className="plain-lyric-line">{line}{translated[index] && <span className="lyric-translation" dir="auto">{translated[index]}</span>}</div>)}</div></div>;
    return <EmptyState compact={compact} icon={<Mic2 size={24}/>} title="Lyrics unavailable" description={lyrics ? "Lyrics haven't been published for this track." : "Play a track to see its lyrics here."}/>;
  }

  return <div className={`lyrics-view${compact ? " is-compact" : ""}${following ? " is-following" : " is-browsing"}`}>
    {translationControl}
    <div ref={scrollRef} className={compact ? "lyrics-scroll inspector-body" : "full-lyrics-scroll"} onWheel={manualScroll} onTouchMove={manualScroll}>
      <div className={compact ? "lyrics-lines" : "full-lyrics-lines"}>
        {intro && <div data-active="true"><InterludeDots progress={clamp01(clockMs / prepared[0].line.start_ms)}/></div>}
        {prepared.map(({ line, end, segments, gap }, index) => {
          const active = index === activeIndex && !interlude;
          const past = atTrackEnd || (activeIndex >= 0 && (index < activeIndex || (index === activeIndex && interlude)));
          const distance = atTrackEnd ? 0 : Math.max(-6, Math.min(6, index - Math.max(0, activeIndex)));
          return <React.Fragment key={`${trackKey ?? "track"}-${line.start_ms}-${index}`}><LyricRow line={line} segments={segments} active={active} distance={distance} past={past} clockMs={active ? clockMs : 0} compact={compact} translation={translated[index]} onSeek={seek}/>
            {index===activeIndex && interlude && <div data-active="true"><InterludeDots progress={clamp01((clockMs-end)/Math.max(1,gap))}/></div>}
          </React.Fragment>;
        })}
      </div>
    </div>
    {!following && <button type="button" className="lyrics-follow-button" onClick={()=>{window.clearTimeout(resumeTimer.current);setFollowing(true);}}>Follow lyrics</button>}
  </div>;
};
