import React, { useEffect, useRef } from "react";
import type { SonoraAudioEngine } from "../audio/AudioEngine";

export const SpectrumCanvas: React.FC<{
  engine: SonoraAudioEngine | null;
  playing: boolean;
  enabled: boolean;
  bars?: number;
  height?: number;
  className?: string;
}> = ({ engine, playing, enabled, bars = 24, height = 28, className = "spectrum-canvas" }) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    if (!enabled || !playing || !engine) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const fft = new Uint8Array(64);
    let raf = 0;

    const render = () => {
      const ok = engine.readFrequencyBars(fft);
      const w = canvas.width;
      const h = canvas.height;
      ctx.clearRect(0, 0, w, h);

      const accent =
        getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() ||
        "#e53935";
      ctx.fillStyle = accent;

      const gap = 3;
      const barW = Math.max(2, (w - gap * (bars - 1)) / bars);

      for (let i = 0; i < bars; i++) {
        const bin = Math.min(fft.length - 1, Math.floor((i / bars) * 44) + 1);
        const norm = ok ? fft[bin] / 255 : 0.08;
        const barH = Math.max(3, Math.round(norm * (h - 2)));
        const x = i * (barW + gap);
        const y = h - barH;
        ctx.globalAlpha = 0.35 + norm * 0.65;
        ctx.beginPath();
        ctx.roundRect(x, y, barW, barH, 2);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
      raf = window.requestAnimationFrame(render);
    };

    raf = window.requestAnimationFrame(render);
    return () => window.cancelAnimationFrame(raf);
  }, [engine, playing, enabled, bars]);

  if (!enabled) return null;

  return (
    <canvas
      ref={canvasRef}
      width={bars * 7}
      height={height}
      className={className}
      aria-hidden="true"
    />
  );
};
