import React, { useEffect, useMemo, useRef, useState } from "react";
import { Mic2 } from "lucide-react";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricsBundle } from "../types";
import { EmptyState } from "./PageChrome";

const InterludeDots: React.FC<{ progress01: number }> = ({ progress01 }) => {
  const dots = [0, 1, 2];
  return (
    <div className="interlude-row" aria-label="Instrumental interlude">
      {dots.map((d) => {
        const threshold = (d + 0.5) / 3;
        const lit = progress01 >= threshold;
        const local = Math.max(0, Math.min(1, (progress01 - d / 3) * 3));
        return (
          <span
            key={d}
            className={`interlude-dot${lit ? " lit" : ""}`}
            style={{ opacity: 0.25 + local * 0.75, transform: `scale(${0.86 + local * 0.22})` }}
          />
        );
      })}
    </div>
  );
};

export const BeautifulLyrics: React.FC<{
  lyrics: LyricsBundle | null;
  loading: boolean;
  engine: SonoraAudioEngine | null;
  nativeActive?: boolean;
  playbackRate?: number;
  playing: boolean;
  fallbackMs: number;
  compact?: boolean;
  syncOffsetMs?: number;
  onSyncOffsetChange?: (ms: number) => void;
  onSeekMs: (ms: number) => void;
}> = ({
  lyrics,
  loading,
  engine,
  nativeActive = false,
  playbackRate = 1,
  playing,
  fallbackMs,
  compact = false,
  syncOffsetMs = 0,
  onSyncOffsetChange,
  onSeekMs,
}) => {
  const [clockMs, setClockMs] = useState(fallbackMs);
  const anchorMsRef = useRef(fallbackMs);
  const anchorWallRef = useRef(performance.now());
  const [localOffsetMs, setLocalOffsetMs] = useState(0);
  const activeOffsetMs = onSyncOffsetChange ? syncOffsetMs : localOffsetMs;
  const setOffset = (next: number) => {
    const clamped = Math.max(-2000, Math.min(2000, next));
    if (onSyncOffsetChange) onSyncOffsetChange(clamped);
    else setLocalOffsetMs(clamped);
  };
  const effectiveMs = Math.max(0, clockMs + activeOffsetMs);
  const activeRef = useRef<HTMLElement | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const manualScrollUntilRef = useRef<number>(0);

  useEffect(() => {
    anchorMsRef.current = fallbackMs;
    anchorWallRef.current = performance.now();
    setClockMs(fallbackMs);
  }, [fallbackMs, playing, playbackRate]);

  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    let lastFrame = 0;
    const tick = (now: number) => {
      raf = window.requestAnimationFrame(tick);
      if (now - lastFrame < 32) return;
      lastFrame = now;
      if (nativeActive) {
        // Interpolate smoothly from the latest WASAPI position poll instead of reading the idle WebAudio element (0ms).
        const elapsed = performance.now() - anchorWallRef.current;
        setClockMs(anchorMsRef.current + Math.max(0, elapsed) * playbackRate);
      } else if (engine) {
        setClockMs(engine.getPreciseTimeMs());
      } else {
        const elapsed = performance.now() - anchorWallRef.current;
        setClockMs(anchorMsRef.current + Math.max(0, elapsed) * playbackRate);
      }
    };
    raf = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(raf);
  }, [playing, engine, nativeActive, playbackRate]);

  const synced = useMemo(() => [...(lyrics?.synced_lines ?? [])].sort((a, b) => a.start_ms - b.start_ms), [lyrics]);

  const preparedLines = useMemo(
    () =>
      synced.map((line, i) => {
        const nextStart = synced[i + 1]?.start_ms;
        const end = line.end_ms > line.start_ms ? line.end_ms : nextStart ?? line.start_ms;
        const effectiveEnd = Math.min(end, nextStart ?? end);
        const words =
          line.word_synced && line.words && line.words.length > 0
            ? line.words
            : [];
        const gapAfterMs = i + 1 < synced.length ? synced[i + 1].start_ms - effectiveEnd : 0;
        return { line, effectiveEnd, words, gapAfterMs };
      }),
    [synced]
  );

  let activeIdx = -1;
  for (let i = 0; i < synced.length; i++) {
    if (effectiveMs >= synced[i].start_ms) {
      activeIdx = i;
    } else {
      break;
    }
  }

  const introGap =
    preparedLines.length > 0 &&
    preparedLines[0].line.start_ms > 4500 &&
    effectiveMs < preparedLines[0].line.start_ms;

  const activeLine = preparedLines[activeIdx];
  const inInterlude = Boolean(activeLine && activeLine.gapAfterMs > 4500 &&
    effectiveMs > activeLine.effectiveEnd && effectiveMs < synced[activeIdx + 1]?.start_ms);

  useEffect(() => {
    manualScrollUntilRef.current = 0;
  }, [lyrics]);

  useEffect(() => {
    const scrollToActive = () => {
      const line = activeRef.current;
      const scroll = scrollRef.current;
      if (!line || !scroll || Date.now() < manualScrollUntilRef.current) return;
      const top = line.getBoundingClientRect().top - scroll.getBoundingClientRect().top;
      const target = scroll.scrollTop + top - (scroll.clientHeight - line.clientHeight) * 0.43;
      const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.dataset.reduceMotion === "true";
      scroll.scrollTo({ top: target, behavior: reduced ? "auto" : "smooth" });
    };
    scrollToActive();
    const observer = new ResizeObserver(scrollToActive);
    if (scrollRef.current) observer.observe(scrollRef.current);
    return () => observer.disconnect();
  }, [activeIdx, introGap, inInterlude, lyrics, loading]);

  if (loading) {
    return (
      <EmptyState compact={compact} icon={<Mic2 size={24}/>} title="Finding lyrics" description="Looking for synced lyrics."/>
    );
  }

  if (lyrics?.instrumental) {
    return (
      <EmptyState compact={compact} icon={<Mic2 size={24}/>} title="Instrumental track" description="Enjoy the music."/>
    );
  }

  if (preparedLines.length === 0) {
    if (lyrics?.plain_lyrics) {
      return (
        <div className={compact ? "inspector-body lyrics-scroll" : "full-lyrics-scroll"}>
          <pre
            className="lyrics-plain"
            style={compact ? undefined : { fontSize: 18, lineHeight: 1.85 }}
          >
            {lyrics.plain_lyrics}
          </pre>
        </div>
      );
    }
    return (
      <EmptyState compact={compact} icon={<Mic2 size={24}/>} title="Lyrics unavailable" description={lyrics ? "Lyrics haven't been published for this track." : "Play a track to see its lyrics here."}/>
    );
  }

  return (
    <div className={`lyrics-view${compact ? " is-compact" : ""}`}>
    <div
      ref={scrollRef}
      className={compact ? "inspector-body lyrics-scroll" : "full-lyrics-scroll"}
      onWheel={() => {
        manualScrollUntilRef.current = Date.now() + 4000;
      }}
    >
      <div className={compact ? "lyrics-lines" : "full-lyrics-lines"}>
        {introGap && (
          <div
            ref={(el) => {
              if (introGap) activeRef.current = el;
            }}
          >
            <InterludeDots
              progress01={Math.max(0, Math.min(1, effectiveMs / preparedLines[0].line.start_ms))}
            />
          </div>
        )}

        {preparedLines.map(({ line, effectiveEnd, words, gapAfterMs }, idx) => {
          const inGapAfter = idx === activeIdx && inInterlude;
          const isActive = idx === activeIdx && !inGapAfter;
          const isPast = idx < activeIdx || (idx === activeIdx && inGapAfter);
          const anchor = activeIdx >= 0 ? activeIdx : 0;
          const dist = Math.abs(idx - anchor);
          const depthClass =
            dist <= 1
              ? ""
              : dist === 2
              ? " depth-near"
              : dist === 3
              ? " depth-mid"
              : " depth-far";
          const baseClass = compact ? "lyric-line" : "full-lyric-line";

          return (
            <React.Fragment key={`${line.start_ms}-${idx}`}>
              <button
                ref={(el) => {
                  if (isActive) activeRef.current = el;
                }}
                type="button"
                className={`${baseClass}${isActive ? " active" : isPast ? " past" : ""}${depthClass}`}
                onClick={() => {
                  manualScrollUntilRef.current = 0;
                  onSeekMs(Math.max(0, line.start_ms - activeOffsetMs));
                }}
              >
                {isActive && words.length > 0 ? (
                  <span className="karaoke-line">
                    {words.map((w, wi) => {
                      const dur = Math.max(40, w.end_ms - w.start_ms);
                      const pct =
                        effectiveMs <= w.start_ms
                          ? 0
                          : effectiveMs >= w.end_ms
                          ? 100
                          : Math.round(((effectiveMs - w.start_ms) / dur) * 100);
                      const needsSpace =
                        wi < words.length - 1 &&
                        !w.text.endsWith(" ") &&
                        !words[wi + 1].text.startsWith(" ");
                      return (
                        <React.Fragment key={`${w.start_ms}-${wi}`}>
                          <span
                            className={`karaoke-word${pct > 0 && pct < 100 ? " singing" : pct >= 100 ? " sung" : ""}`}
                            style={{ "--fill": `${pct}%` } as React.CSSProperties}
                          >
                            {w.text}
                          </span>
                          {needsSpace ? " " : ""}
                        </React.Fragment>
                      );
                    })}
                  </span>
                ) : (
                  line.text || "\u00b7 \u00b7 \u00b7"
                )}
              </button>

              {inGapAfter && (
                <div
                  ref={(el) => {
                    if (inGapAfter) activeRef.current = el;
                  }}
                >
                  <InterludeDots
                    progress01={Math.max(
                      0,
                      Math.min(1, (effectiveMs - effectiveEnd) / Math.max(1, gapAfterMs))
                    )}
                  />
                </div>
              )}
            </React.Fragment>
          );
        })}
      </div>
    </div>
      {lyrics?.source && (
        <div className="lyrics-source-caption">
          <span>Synced via {lyrics.source}</span>
          <span className="lyrics-sync-controls">
            <button
              type="button"
              className="lyrics-sync-btn"
              onClick={() => setOffset(activeOffsetMs - 100)}
              title="Delay lyrics by 100 ms"
            >
              -0.1s
            </button>
            <button
              type="button"
              className="lyrics-sync-btn"
              onClick={() => setOffset(0)}
              title="Reset lyrics timing offset"
            >
              {activeOffsetMs === 0
                ? "0.0s"
                : `${activeOffsetMs > 0 ? "+" : ""}${(activeOffsetMs / 1000).toFixed(1)}s`}
            </button>
            <button
              type="button"
              className="lyrics-sync-btn"
              onClick={() => setOffset(activeOffsetMs + 100)}
              title="Advance lyrics by 100 ms"
            >
              +0.1s
            </button>
          </span>
        </div>
      )}
    </div>
  );
};
