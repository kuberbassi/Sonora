import { useCallback, useEffect, useRef, useState } from "react";

export interface SquishSwitchProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  label?: string;
  disabled?: boolean;
  width?: number;
  height?: number;
  ariaLabel?: string;
  className?: string;
}

const TRACK_PAD = 3;

export function SquishSwitch({
  checked,
  onChange,
  label,
  disabled = false,
  width = 48,
  height = 26,
  ariaLabel,
  className = "",
}: SquishSwitchProps) {
  const thumbSize = height - TRACK_PAD * 2;
  const maxTravel = Math.max(1, width - TRACK_PAD * 2 - thumbSize);
  const targetX = checked ? maxTravel : 0;

  const trackRef = useRef<HTMLButtonElement | null>(null);
  const thumbRef = useRef<HTMLSpanElement | null>(null);
  const xRef = useRef(targetX);
  const velRef = useRef(0);
  const rafRef = useRef<number | null>(null);
  const dragRef = useRef<{
    pointerId: number;
    startClientX: number;
    startX: number;
    moved: boolean;
  } | null>(null);
  const [dragging, setDragging] = useState(false);

  const applyThumbTransform = useCallback((x: number, velocity: number) => {
    const el = thumbRef.current;
    if (!el) return;
    const stretch = Math.min(0.36, Math.abs(velocity) / 600);
    const sx = 1 + stretch;
    const sy = 1 / (1 + stretch * 0.45);
    const clampedX = Math.max(-2, Math.min(maxTravel + 2, x));
    el.style.transform = `translate3d(${clampedX.toFixed(2)}px, 0, 0) scale(${sx.toFixed(3)}, ${sy.toFixed(3)})`;
  }, [maxTravel]);

  useEffect(() => {
    if (dragging) return;
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }

    let lastTime = performance.now();
    const stiffness = 460;
    const damping = 26;

    const tick = (now: number) => {
      const dt = Math.min(0.032, Math.max(0.004, (now - lastTime) / 1000));
      lastTime = now;

      const disp = targetX - xRef.current;
      const accel = stiffness * disp - damping * velRef.current;
      velRef.current += accel * dt;
      xRef.current += velRef.current * dt;

      applyThumbTransform(xRef.current, velRef.current);

      if (Math.abs(disp) < 0.08 && Math.abs(velRef.current) < 0.8) {
        xRef.current = targetX;
        velRef.current = 0;
        applyThumbTransform(targetX, 0);
        rafRef.current = null;
        return;
      }
      rafRef.current = requestAnimationFrame(tick);
    };

    if (Math.abs(targetX - xRef.current) > 0.1 || Math.abs(velRef.current) > 0.5) {
      rafRef.current = requestAnimationFrame(tick);
    } else {
      xRef.current = targetX;
      applyThumbTransform(targetX, 0);
    }

    return () => {
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };
  }, [targetX, dragging, applyThumbTransform]);

  const handlePointerDown = (e: React.PointerEvent<HTMLButtonElement>) => {
    if (disabled) return;
    if (e.button !== 0 && e.pointerType === "mouse") return;
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = {
      pointerId: e.pointerId,
      startClientX: e.clientX,
      startX: xRef.current,
      moved: false,
    };
    setDragging(true);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLButtonElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== e.pointerId) return;
    const dx = e.clientX - drag.startClientX;
    if (Math.abs(dx) > 3) drag.moved = true;
    const nextX = Math.max(0, Math.min(maxTravel, drag.startX + dx));
    const syntheticVel = (nextX - xRef.current) * 28;
    xRef.current = nextX;
    velRef.current = syntheticVel;
    applyThumbTransform(nextX, syntheticVel);
  };

  const handlePointerEnd = (e: React.PointerEvent<HTMLButtonElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== e.pointerId) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    const wasMoved = drag.moved;
    dragRef.current = null;
    setDragging(false);
    if (wasMoved) {
      const nextChecked = xRef.current >= maxTravel * 0.5;
      if (nextChecked !== checked) {
        onChange(nextChecked);
      }
    } else {
      onChange(!checked);
    }
  };

  return (
    <span className={`squish-switch ${disabled ? "is-disabled" : ""} ${className}`}>
      <button
        ref={trackRef}
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={ariaLabel || label || "Toggle option"}
        disabled={disabled}
        className={`squish-switch-track ${checked ? "is-checked" : ""}`}
        style={{ width, height, padding: TRACK_PAD }}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerEnd}
        onPointerCancel={handlePointerEnd}
        onKeyDown={(e) => {
          if (e.key === " " || e.key === "Enter") {
            e.preventDefault();
            if (!disabled) onChange(!checked);
          }
        }}
      >
        <span
          ref={thumbRef}
          className="squish-switch-thumb"
          style={{ width: thumbSize, height: thumbSize }}
        />
      </button>
      {label && (
        <span
          className="squish-switch-label"
          onClick={() => {
            if (!disabled) onChange(!checked);
          }}
        >
          {label}
        </span>
      )}
    </span>
  );
}
