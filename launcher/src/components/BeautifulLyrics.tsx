import React, { useEffect, useMemo, useRef, useState } from "react";
import { Mic2 } from "lucide-react";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricWord, LyricsBundle } from "../types";

/** Estimates word spans weighted by syllable length when provider supplies line-level timestamps only. */
function interpolateLineWords(text: string, startMs: number, endMs: number): LyricWord[] {
  const tokens = text.trim().split(/\s+/).filter(Boolean);
  if (tokens.length === 0) return [];
  const totalDur = Math.min(Math.max(endMs - startMs, 900), Math.max(1800, tokens.length * 620));
  const weights = tokens.map(
    (w) => Math.max(1.5, w.replace(/[^a-zA-Z0-9]/g, "").length || 2) + 1.2
  );
  const sumW = weights.reduce((a, b) => a + b, 0);

  let cursor = startMs;
  return tokens.map((tok, i) => {
    const share = (weights[i] / sumW) * totalDur;
    const wStart = Math.round(cursor);
    cursor += share;
    const wEnd = i === tokens.length - 1 ? Math.round(startMs + totalDur) : Math.round(cursor);
    return {
      text: tok,
      start_ms: wStart,
      end_ms: Math.max(wStart + 60, wEnd),
    };
  });
}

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
  const manualScrollUntilRef = useRef<number>(0);

  useEffect(() => {
    anchorMsRef.current = fallbackMs;
    anchorWallRef.current = performance.now();
    setClockMs(fallbackMs);
  }, [fallbackMs]);

  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const tick = () => {
      if (nativeActive) {
        // Interpolate smoothly from the latest WASAPI position poll instead of reading the idle WebAudio element (0ms).
        const elapsed = performance.now() - anchorWallRef.current;
        setClockMs(anchorMsRef.current + Math.max(0, elapsed));
      } else if (engine) {
        setClockMs(engine.getPreciseTimeMs());
      } else {
        const elapsed = performance.now() - anchorWallRef.current;
        setClockMs(anchorMsRef.current + Math.max(0, elapsed));
      }
      raf = window.requestAnimationFrame(tick);
    };
    raf = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(raf);
  }, [playing, engine, nativeActive]);

  const synced = lyrics?.synced_lines ?? [];

  const preparedLines = useMemo(
    () =>
      synced.map((line, i) => {
        const nextStart = synced[i + 1]?.start_ms ?? line.end_ms;
        const effectiveEnd = Math.max(line.start_ms + 300, Math.min(line.end_ms, nextStart));
        const words =
          line.word_synced && line.words && line.words.length > 0
            ? line.words
            : interpolateLineWords(line.text || "", line.start_ms, effectiveEnd);
        const gapAfterMs = i + 1 < synced.length ? synced[i + 1].start_ms - effectiveEnd : 0;
        return { line, effectiveEnd, words, gapAfterMs };
      }),
    [synced]
  );

  let activeIdx = -1;
  for (let i = 0; i < synced.length; i++) {
    if (effectiveMs + 50 >= synced[i].start_ms) {
      activeIdx = i;
    } else {
      break;
    }
  }

  const introGap =
    preparedLines.length > 0 &&
    preparedLines[0].line.start_ms > 4500 &&
    clockMs < preparedLines[0].line.start_ms - 350;

  useEffect(() => {
    if (!activeRef.current) return;
    if (Date.now() < manualScrollUntilRef.current) return;
    activeRef.current.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [activeIdx, introGap]);

  if (loading) {
    return (
      <div className="empty-state">
        <p>Loading synced lyrics</p>
      </div>
    );
  }

  if (lyrics?.instrumental) {
    return (
      <div className="empty-state">
        <Mic2 size={20} />
        <p>Instrumental track</p>
      </div>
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
      <div className="empty-state">
        <Mic2 size={20} />
        <p>No lyrics available for this track</p>
      </div>
    );
  }

  return (
    <div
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
          const inGapAfter =
            gapAfterMs > 4500 &&
            effectiveMs > effectiveEnd + 250 &&
            effectiveMs < preparedLines[idx + 1].line.start_ms - 250;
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
                  onSeekMs(line.start_ms);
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
                  line.text || "· · ·"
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
      {lyrics?.source && (
        <div className="lyrics-source-caption">
          <span>Synced via {lyrics.source}</span>
          <span className="lyrics-sync-controls">
            <button
              type="button"
              className="lyrics-sync-btn"
              onClick={() => setOffset(activeOffsetMs - 100)}
              title="Lyrics earlier (-100ms)"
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
              title="Lyrics later (+100ms)"
            >
              +0.1s
            </button>
          </span>
        </div>
      )}
    </div>
  );
};
