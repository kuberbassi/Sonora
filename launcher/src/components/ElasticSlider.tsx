import React, { useCallback, useEffect, useRef, useState } from "react";

interface ElasticSliderProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  className?: string;
  height?: number;
  disabled?: boolean;
  wavy?: boolean;
  playing?: boolean;
  /** Enables fine mouse-wheel & trackpad scrolling adjustment over the slider. */
  wheelControl?: boolean;
  /** Optional live value badge formatter shown above the thumb while hovering, scrolling, or dragging. */
  formatValueBubble?: (value: number) => string;
  /** When true, dragging previews at 120fps locally without spamming backend seeks until release. */
  commitOnRelease?: boolean;
  onPreviewChange?: (value: number | null) => void;
  onChange: (value: number) => void;
  ariaLabel?: string;
}

/**
 * Interactive range slider with smooth rubber-band elastic overflow when dragged beyond track bounds
 * and fluid track thickness expansion while active. Supports 0ms local scrub preview on drag.
 */
export const ElasticSlider: React.FC<ElasticSliderProps> = ({
  value,
  min = 0,
  max = 100,
  step = 1,
  className = "",
  height = 5,
  disabled = false,
  wavy = false,
  playing = false,
  wheelControl = false,
  formatValueBubble,
  commitOnRelease = false,
  onPreviewChange,
  onChange,
  ariaLabel,
}) => {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [hoverValue, setHoverValue] = useState<number | null>(null);
  const [wheelPreview, setWheelPreview] = useState<number | null>(null);
  const wheelPreviewRef = useRef<number | null>(null);
  const currentValueRef = useRef(value);
  const wheelChangeRef = useRef(onChange);
  currentValueRef.current = value;
  wheelChangeRef.current = onChange;
  const wheelTimerRef = useRef<number | null>(null);
  const [dragValue, setDragValue] = useState<number | null>(null);
  const dragValueRef = useRef<number | null>(null);
  const [region, setRegion] = useState<"left" | "middle" | "right">("middle");
  const [overflowPx, setOverflowPx] = useState(0);

  const effectiveValue = dragging && dragValue !== null ? dragValue : wheelPreview ?? value;
  const safeSpan = max > min ? max - min : 1;
  const pct = Math.max(0, Math.min(100, ((effectiveValue - min) / safeSpan) * 100));

  const computeFromClientX = useCallback(
    (clientX: number, commitNow: boolean) => {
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
      dragValueRef.current = clamped;
      setDragValue(clamped);
      if (commitOnRelease && !commitNow) {
        onPreviewChange?.(clamped);
      } else {
        onPreviewChange?.(null);
        onChange(clamped);
      }
    },
    [min, max, safeSpan, step, commitOnRelease, onPreviewChange, onChange]
  );

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    computeFromClientX(e.clientX, !commitOnRelease);
  };

  const onPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) {
      if (formatValueBubble && commitOnRelease && !disabled) {
        const bounds = e.currentTarget.getBoundingClientRect();
        const fraction = Math.max(0, Math.min(1, (e.clientX - bounds.left) / Math.max(1, bounds.width)));
        setHoverValue(min + fraction * safeSpan);
      }
      return;
    }
    computeFromClientX(e.clientX, !commitOnRelease);
  };

  const onPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    const finalVal = dragValueRef.current;
    setDragging(false);
    setDragValue(null);
    dragValueRef.current = null;
    setRegion("middle");
    setOverflowPx(0);
    onPreviewChange?.(null);
    if (commitOnRelease && finalVal !== null) {
      onChange(finalVal);
    }
  };

  const scaleX = dragging && overflowPx > 0 ? 1 + overflowPx / 110 : 1;
  const scaleY = dragging ? Math.max(0.76, 1 - overflowPx / 72) : 1;
  const shiftX =
    region === "left" ? -overflowPx * 0.45 : region === "right" ? overflowPx * 0.45 : 0;

  useEffect(() => {
    const node = trackRef.current;
    if (!node || !wheelControl || disabled) return;
    const handleWheel = (event: WheelEvent) => {
      const delta = Math.abs(event.deltaY) >= Math.abs(event.deltaX) ? event.deltaY : event.deltaX;
      if (delta === 0) return;
      event.preventDefault();
      event.stopPropagation();
      const unit = Math.max(step, safeSpan * .005) * (event.shiftKey ? 4 : 1);
      const raw = (wheelPreviewRef.current ?? currentValueRef.current) - Math.sign(delta) * unit;
      const snapped = step > 0 ? min + Math.round((raw-min)/step)*step : raw;
      const next = Math.max(min,Math.min(max,Number(snapped.toFixed(4))));
      wheelPreviewRef.current = next;
      wheelChangeRef.current(next);
      setWheelPreview(next);
      if (wheelTimerRef.current !== null) window.clearTimeout(wheelTimerRef.current);
      wheelTimerRef.current = window.setTimeout(() => { wheelPreviewRef.current = null; setWheelPreview(null); }, 600);
    };
    node.addEventListener("wheel", handleWheel, { passive: false });
    return () => { node.removeEventListener("wheel", handleWheel); if (wheelTimerRef.current !== null) window.clearTimeout(wheelTimerRef.current); wheelPreviewRef.current = null; };
  }, [wheelControl, disabled, min, max, safeSpan, step]);

  const bubbleValue = !dragging && commitOnRelease && hoverValue !== null ? hoverValue : effectiveValue;
  const bubblePct = Math.max(0, Math.min(100, (bubbleValue - min) / safeSpan * 100));
  const showBubble = !disabled && Boolean(formatValueBubble) && (dragging || hovered || wheelPreview !== null);

  return (
    <div
      ref={trackRef}
      role="slider"
      tabIndex={0}
      aria-label={ariaLabel}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={effectiveValue}
      className={`elastic-slider${dragging ? " is-dragging" : ""}${disabled ? " is-disabled" : ""} ${className}`}
      style={{ "--es-height": `${height}px` } as React.CSSProperties}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => { setHovered(false); setHoverValue(null); }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onKeyDown={(e) => {
        if (disabled) return;
        const delta = Math.max(step, safeSpan * .005) * (e.shiftKey ? 4 : 1);
        if (e.key === "ArrowRight" || e.key === "ArrowUp") {
          e.preventDefault();
          onChange(Math.min(max, Number((value + delta).toFixed(4))));
        } else if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
          e.preventDefault();
          onChange(Math.max(min, Number((value - delta).toFixed(4))));
        }
      }}
    >
      {showBubble && formatValueBubble && (
        <span className="elastic-slider-value-bubble" style={{ left: `${bubblePct}%` }}>
          {formatValueBubble(bubbleValue)}
        </span>
      )}
      <div
        className={`elastic-slider-track${wavy ? " is-wavy" : ""}${wavy && playing ? " is-playing" : ""}`}
        style={{
          transformOrigin: region === "left" ? "right center" : region === "right" ? "left center" : "center",
          transform: `translate3d(${shiftX}px, 0, 0) scaleX(${scaleX}) scaleY(${scaleY})`,
        }}
      >
        {wavy ? (
          <>
            <div className="elastic-slider-wave-clip" style={{ width: `${pct}%` }}>
              <div className="elastic-slider-wave-strip" />
            </div>
            <div className="elastic-slider-end-dot" />
          </>
        ) : (
          <div className="elastic-slider-fill" style={{ width: `${pct}%` }} />
        )}
        <div className="elastic-slider-thumb" style={{ left: `${pct}%` }} />
      </div>
    </div>
  );
};
