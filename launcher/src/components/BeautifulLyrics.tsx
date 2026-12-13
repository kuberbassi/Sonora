import React, { useEffect, useRef, useState } from "react";
import { Mic2 } from "lucide-react";
import type { SonoraAudioEngine } from "../audio/AudioEngine";
import type { LyricsBundle } from "../types";

export const BeautifulLyrics: React.FC<{
  lyrics: LyricsBundle | null;
  loading: boolean;
  engine: SonoraAudioEngine | null;
  playing: boolean;
  fallbackMs: number;
  blurLines: boolean;
  compact?: boolean;
  onSeekMs: (ms: number) => void;
}> = ({
  lyrics,
  loading,
  engine,
  playing,
  fallbackMs,
  blurLines,
  compact = false,
  onSeekMs,
}) => {
  const [clockMs, setClockMs] = useState(fallbackMs);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const activeRef = useRef<HTMLButtonElement | null>(null);
  const manualScrollUntilRef = useRef<number>(0);

  // Sync to fallbackMs on seek / pause
  useEffect(() => {
    setClockMs(fallbackMs);
  }, [fallbackMs]);

  // 60/120Hz rAF karaoke clock isolated inside lyrics stage (zero global App re-renders)
  useEffect(() => {
    if (!playing || !engine) return;
    let raf = 0;
    const tick = () => {
      setClockMs(engine.getPreciseTimeMs());
      raf = window.requestAnimationFrame(tick);
    };
    raf = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(raf);
  }, [playing, engine]);

  const synced = lyrics?.synced_lines ?? [];
  let activeIdx = -1;
  for (let i = 0; i < synced.length; i++) {
    if (clockMs + 60 >= synced[i].start_ms) {
      activeIdx = i;
    } else {
      break;
    }
  }

  useEffect(() => {
    if (activeIdx < 0 || !activeRef.current) return;
    if (Date.now() < manualScrollUntilRef.current) return;
    activeRef.current.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [activeIdx]);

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

  if (synced.length === 0) {
    if (lyrics?.plain_lyrics) {
      return (
        <div className={compact ? "inspector-body" : "full-lyrics-scroll"}>
          <pre className="lyrics-plain" style={compact ? undefined : { fontSize: 18, lineHeight: 1.8 }}>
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
      ref={scrollRef}
      className={compact ? "inspector-body lyrics-scroll" : "full-lyrics-scroll"}
      onWheel={() => {
        manualScrollUntilRef.current = Date.now() + 4000;
      }}
    >
      <div className={compact ? "lyrics-lines" : "full-lyrics-lines"}>
        {synced.map((line, idx) => {
          const isActive = idx === activeIdx;
          const isPast = idx < activeIdx;
          const dist = activeIdx >= 0 ? Math.abs(idx - activeIdx) : 0;
          const depthClass =
            !blurLines || dist <= 1 ? "" : dist === 2 ? " depth-near" : " depth-far";
          const baseClass = compact ? "lyric-line" : "full-lyric-line";

          const hasWords = line.word_synced && line.words && line.words.length > 0;

          return (
            <button
              key={`${line.start_ms}-${idx}`}
              ref={isActive ? activeRef : undefined}
              type="button"
              className={`${baseClass}${isActive ? " active" : isPast ? " past" : ""}${depthClass}`}
              onClick={() => {
                manualScrollUntilRef.current = 0;
                onSeekMs(line.start_ms);
              }}
            >
              {hasWords && isActive ? (
                <span className="karaoke-line">
                  {line.words.map((w, wi) => {
                    const dur = Math.max(40, w.end_ms - w.start_ms);
                    const pct =
                      clockMs <= w.start_ms
                        ? 0
                        : clockMs >= w.end_ms
                        ? 100
                        : Math.round(((clockMs - w.start_ms) / dur) * 100);
                    const sung = pct > 0;
                    const needsSpace =
                      wi < line.words.length - 1 &&
                      !w.text.endsWith(" ") &&
                      !line.words[wi + 1].text.startsWith(" ");
                    return (
                      <span
                        key={`${w.start_ms}-${wi}`}
                        className={`karaoke-word${sung ? " sung" : ""}`}
                        style={
                          {
                            "--fill": `${pct}%`,
                          } as React.CSSProperties
                        }
                      >
                        {w.text}
                        {needsSpace ? " " : ""}
                      </span>
                    );
                  })}
                </span>
              ) : (
                line.text || "· · ·"
              )}
            </button>
          );
        })}
      </div>
      {lyrics?.source && (
        <div className="lyrics-source-caption">Synced via {lyrics.source}</div>
      )}
    </div>
  );
};
