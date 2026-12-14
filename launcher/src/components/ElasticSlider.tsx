import React, { useCallback, useRef, useState } from "react";

interface ElasticSliderProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  className?: string;
  height?: number;
  disabled?: boolean;
  onChange: (value: number) => void;
  ariaLabel?: string;
}

/**
 * Interactive range slider with smooth rubber-band elastic overflow when dragged beyond track bounds
 * and fluid track thickness expansion while active.
 */
export const ElasticSlider: React.FC<ElasticSliderProps> = ({
  value,
  min = 0,
  max = 100,
  step = 1,
  className = "",
  height = 5,
  disabled = false,
  onChange,
  ariaLabel,
}) => {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [region, setRegion] = useState<"left" | "middle" | "right">("middle");
  const [overflowPx, setOverflowPx] = useState(0);

  const safeSpan = max > min ? max - min : 1;
  const pct = Math.max(0, Math.min(100, ((value - min) / safeSpan) * 100));

  const computeFromClientX = useCallback(
    (clientX: number) => {
      const el = trackRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0) return;

      const rel = clientX - rect.left;
      if (rel < 0) {
        setRegion("left");
        setOverflowPx(Math.min(18, Math.pow(Math.abs(rel), 0.72)));
      } else if (rel > rect.width) {
        setRegion("right");
        setOverflowPx(Math.min(18, Math.pow(rel - rect.width, 0.72)));
      } else {
        setRegion("middle");
        setOverflowPx(0);
      }

      const ratio = Math.max(0, Math.min(1, rel / rect.width));
      const raw = min + ratio * safeSpan;
      const snapped = step > 0 ? Math.round(raw / step) * step : raw;
      const clamped = Math.max(min, Math.min(max, Number(snapped.toFixed(4))));
      onChange(clamped);
    },
    [min, max, safeSpan, step, onChange]
  );

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    computeFromClientX(e.clientX);
  };

  const onPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    computeFromClientX(e.clientX);
  };

  const onPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    setDragging(false);
    setRegion("middle");
    setOverflowPx(0);
  };

  const scaleX = dragging && overflowPx > 0 ? 1 + overflowPx / 110 : 1;
  const scaleY = dragging ? Math.max(0.76, 1 - overflowPx / 72) : 1;
  const shiftX =
    region === "left" ? -overflowPx * 0.45 : region === "right" ? overflowPx * 0.45 : 0;

  return (
    <div
      ref={trackRef}
      role="slider"
      tabIndex={0}
      aria-label={ariaLabel}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      className={`elastic-slider${dragging ? " is-dragging" : ""}${disabled ? " is-disabled" : ""} ${className}`}
      style={{ "--es-height": `${height}px` } as React.CSSProperties}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onKeyDown={(e) => {
        if (disabled) return;
        const delta = Math.max(step, safeSpan * 0.05);
        if (e.key === "ArrowRight" || e.key === "ArrowUp") {
          e.preventDefault();
          onChange(Math.min(max, value + delta));
        } else if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
          e.preventDefault();
          onChange(Math.max(min, value - delta));
        }
      }}
    >
      <div
        className="elastic-slider-track"
        style={{
          transformOrigin: region === "left" ? "right center" : region === "right" ? "left center" : "center",
          transform: `translate3d(${shiftX}px, 0, 0) scaleX(${scaleX}) scaleY(${scaleY})`,
        }}
      >
        <div className="elastic-slider-fill" style={{ width: `${pct}%` }} />
        <div className="elastic-slider-thumb" style={{ left: `${pct}%` }} />
      </div>
    </div>
  );
};
