import React, { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Languages, Mic2 } from "lucide-react";
import { api } from "../api";
import { GlideSelect } from "./GlideSelect";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricLine, LyricWord, LyricsBundle } from "../types";
import { EmptyState } from "./PageChrome";

const lyricLanguages = "ar,en,fr,es,de,it,pt,ru,tr,fa,ur,hi,bn,pa,ta,te,ml,kn,mr,gu,ne,si,my,km,lo,th,vi,id,ms,tl,zh-CN,zh-TW,ja,ko,nl,sv,no,da,fi,pl,cs,sk,hu,ro,bg,hr,sr,sl,uk,be,el,he,am,sw,ha,yo,ig,so,af,ca,eu,gl,is,ga,lt,lv,et,mk,sq,az,ka,hy,kk,uz,mn,yi,la,eo".split(",");
const languageNames = new Intl.DisplayNames(["en"], {type:"language"});
const translationOptions = [{value:"",label:"Original lyrics"}, ...lyricLanguages.map(code => ({value:code,label:languageNames.of(code) || code})).sort((a,b)=>a.label.localeCompare(b.label))];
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
  lyrics: LyricsBundle | null;
  loading: boolean;
  clockReady: boolean;
  engine: SonoraAudioEngine | null;
  nativeActive?: boolean;
  playbackRate?: number;
  playing: boolean;
  fallbackMs: number;
  compact?: boolean;
  onSeekMs: (ms: number) => void;
}> = ({ lyrics, loading, clockReady, engine, nativeActive = false, playbackRate = 1, playing, fallbackMs, compact = false, onSeekMs }) => {
  const [clockMs, setClockMs] = useState(fallbackMs);
  const [following, setFollowing] = useState(true);
  const anchor = useRef({ ms: fallbackMs, wall: performance.now(), advancing: false });
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const resumeTimer = useRef<number | undefined>(undefined);
  const seekRef = useRef(onSeekMs);
  seekRef.current = onSeekMs;

  useEffect(() => {
    anchor.current = { ms: fallbackMs, wall: performance.now(), advancing: clockReady && playing && fallbackMs > anchor.current.ms };
    setClockMs(clockReady ? fallbackMs : 0);
  }, [fallbackMs, playing, playbackRate, clockReady]);

  const synced = useMemo(() => [...(lyrics?.synced_lines ?? [])].sort((a,b) => a.start_ms - b.start_ms), [lyrics]);
  const [target, setTarget] = useState(() => localStorage.getItem("sonora:lyrics-translation") || "");
  const [translated, setTranslated] = useState<(string | null)[]>([]);
  const [translationStatus, setTranslationStatus] = useState<"idle" | "loading" | "error">("idle");
  const sourceLines = useMemo(() => synced.length ? synced.map(line=>line.text) : (lyrics?.plain_lyrics?.split("\n") ?? []), [synced, lyrics?.plain_lyrics]);
  useEffect(() => {
    let current = true;
    setTranslated([]);
    if (!target || !sourceLines.length) { setTranslationStatus("idle"); return; }
    setTranslationStatus("loading");
    getTranslation(sourceLines,target).then(lines => {
      if (current) { setTranslated(lines); setTranslationStatus("idle"); }
    }).catch(()=>{ if (current) setTranslationStatus("error"); });
    return () => { current = false; };
  }, [sourceLines, target]);
  const translationControl = <div className="lyrics-translation-control">
    <Languages size={16}/>
    <GlideSelect ariaLabel="Translate lyrics" value={target} options={translationOptions} onChange={value=>{setTarget(value); try { localStorage.setItem("sonora:lyrics-translation",value); } catch {}}}/>
    {translationStatus !== "idle" && <span role="status">{translationStatus === "loading" ? "Translating" : "Unavailable"}</span>}
  </div>;
  const prepared = useMemo(() => synced.map((line, i) => {
    const nextStart = synced[i + 1]?.start_ms;
    const end = Math.min(line.end_ms > line.start_ms ? line.end_ms : nextStart ?? line.start_ms + 1200, nextStart ?? Infinity);
    return { line, end, segments: lineSegments(line, end), gap: nextStart === undefined ? 0 : Math.max(0, nextStart - end) };
  }), [synced]);

  useEffect(() => {
    if (!clockReady || !playing || loading || prepared.length === 0) return;
    let frame = 0;
    let last = 0;
    const tick = (now: number) => {
      frame = requestAnimationFrame(tick);
      if (now - last < 12) return;
      last = now;
      const nativePosition = anchor.current.ms + (anchor.current.advancing ? Math.min(320, Math.max(0, now - anchor.current.wall)) * playbackRate : 0);
      const position = nativeActive || !engine ? nativePosition : engine.getPreciseTimeMs();
      if (Number.isFinite(position)) setClockMs(Math.max(0, position));
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [playing, loading, prepared, engine, nativeActive, playbackRate, clockReady]);

  let lo = 0, hi = synced.length;
  while (lo < hi) { const middle = (lo + hi) >>> 1; if (synced[middle].start_ms <= clockMs) lo = middle + 1; else hi = middle; }
  const activeIndex = lo - 1;
  const activeLine = prepared[activeIndex];
  const intro = activeIndex < 0 && prepared.length > 0 && prepared[0].line.start_ms > 4500;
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
  useEffect(() => { setFollowing(true); return () => window.clearTimeout(resumeTimer.current); }, [lyrics]);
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
          return <React.Fragment key={`${line.start_ms}-${index}`}><LyricRow line={line} segments={segments} active={active} distance={Math.max(-6, Math.min(6, index-Math.max(0,activeIndex)))} past={index<activeIndex || (index===activeIndex && interlude)} clockMs={active ? clockMs : 0} compact={compact} translation={translated[index]} onSeek={seek}/>
            {index===activeIndex && interlude && <div data-active="true"><InterludeDots progress={clamp01((clockMs-end)/Math.max(1,gap))}/></div>}
          </React.Fragment>;
        })}
      </div>
    </div>
    {!following && <button type="button" className="lyrics-follow-button" onClick={()=>{window.clearTimeout(resumeTimer.current);setFollowing(true);}}>Follow lyrics</button>}
  </div>;
};
