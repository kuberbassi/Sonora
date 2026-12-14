import { useCallback, useEffect, useRef, type ReactNode } from "react";
import { AlertCircle, Check, Info, Undo2, X } from "lucide-react";

export type SwipeToastVariant = "success" | "info" | "error";

export interface SwipeToastProps {
  toastKey?: number | string;
  title: string;
  description?: string;
  variant?: SwipeToastVariant;
  icon?: ReactNode;
  undoLabel?: string;
  onUndo?: () => void;
  open?: boolean;
  onClose: () => void;
  duration?: number;
  fuse?: "bottom" | "top" | "none";
  compact?: boolean;
  className?: string;
}

export function SwipeToast({
  toastKey,
  title,
  description,
  variant = "success",
  icon,
  undoLabel = "Undo",
  onUndo,
  open = true,
  onClose,
  duration = 3800,
  fuse = "bottom",
  compact = true,
  className = "",
}: SwipeToastProps) {
  const cardRef = useRef<HTMLDivElement | null>(null);
  const fuseRef = useRef<HTMLDivElement | null>(null);
  const fuseAnimRef = useRef<Animation | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  const remainingRef = useRef(duration);
  const startedAtRef = useRef(0);
  const pausedRef = useRef(false);
  const offsetYRef = useRef(0);
  const snapRafRef = useRef<number | null>(null);
  const dragRef = useRef<{
    pointerId: number;
    startY: number;
    lastY: number;
    lastT: number;
    vy: number;
  } | null>(null);

  const dismiss = useCallback(() => {
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
    fuseAnimRef.current?.cancel();
    fuseAnimRef.current = null;
    onCloseRef.current();
  }, []);

  useEffect(() => {
    if (!open || !duration || duration <= 0) return;
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }

    offsetYRef.current = 0;
    pausedRef.current = false;
    remainingRef.current = duration;
    startedAtRef.current = performance.now();

    const cardEl = cardRef.current;
    if (cardEl) {
      cardEl.style.transform = "translate3d(-50%, 0, 0)";
      cardEl.style.opacity = "1";
    }

    const fuseEl = fuseRef.current;
    if (fuseEl && fuse !== "none") {
      fuseAnimRef.current?.cancel();
      fuseAnimRef.current = fuseEl.animate(
        [{ transform: "scaleX(1)" }, { transform: "scaleX(0)" }],
        { duration, easing: "linear", fill: "forwards" }
      );
    }

    closeTimerRef.current = window.setTimeout(() => {
      dismiss();
    }, duration);

    return () => {
      if (closeTimerRef.current !== null) {
        window.clearTimeout(closeTimerRef.current);
        closeTimerRef.current = null;
      }
      fuseAnimRef.current?.cancel();
      fuseAnimRef.current = null;
    };
  }, [open, duration, fuse, toastKey, title, dismiss]);

  const snapBack = () => {
    const el = cardRef.current;
    if (!el) return;
    if (snapRafRef.current !== null) cancelAnimationFrame(snapRafRef.current);
    let y = offsetYRef.current;
    let vel = 0;
    let last = performance.now();

    const frame = (now: number) => {
      const dt = Math.min(0.032, Math.max(0.004, (now - last) / 1000));
      last = now;
      const accel = -420 * y - 28 * vel;
      vel += accel * dt;
      y += vel * dt;
      offsetYRef.current = y;
      el.style.transform = `translate3d(-50%, ${y.toFixed(1)}px, 0)`;
      el.style.opacity = `${Math.max(0.35, 1 - Math.max(0, y) / 96).toFixed(3)}`;
      if (Math.abs(y) < 0.3 && Math.abs(vel) < 2) {
        offsetYRef.current = 0;
        el.style.transform = "translate3d(-50%, 0, 0)";
        el.style.opacity = "1";
        snapRafRef.current = null;
        return;
      }
      snapRafRef.current = requestAnimationFrame(frame);
    };
    snapRafRef.current = requestAnimationFrame(frame);
  };

  if (!open) return null;

  const defaultIcon =
    variant === "error" ? (
      <AlertCircle size={14} />
    ) : variant === "info" ? (
      <Info size={14} />
    ) : (
      <Check size={14} />
    );

  return (
    <div
      ref={cardRef}
      role={variant === "error" ? "alert" : "status"}
      aria-live={variant === "error" ? "assertive" : "polite"}
      className={`swipe-toast is-${variant} ${compact ? "is-compact" : ""} ${className}`}
      onMouseEnter={() => {
        if (!pausedRef.current && duration > 0) {
          pausedRef.current = true;
          const elapsed = performance.now() - startedAtRef.current;
          remainingRef.current = Math.max(400, remainingRef.current - elapsed);
          fuseAnimRef.current?.pause();
          if (closeTimerRef.current !== null) {
            window.clearTimeout(closeTimerRef.current);
            closeTimerRef.current = null;
          }
        }
      }}
      onMouseLeave={() => {
        if (pausedRef.current && duration > 0) {
          pausedRef.current = false;
          startedAtRef.current = performance.now();
          fuseAnimRef.current?.play();
          closeTimerRef.current = window.setTimeout(dismiss, remainingRef.current);
        }
      }}
      onPointerDown={(e) => {
        if ((e.target as HTMLElement).closest("button")) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        dragRef.current = {
          pointerId: e.pointerId,
          startY: e.clientY,
          lastY: e.clientY,
          lastT: performance.now(),
          vy: 0,
        };
      }}
      onPointerMove={(e) => {
        const drag = dragRef.current;
        const el = cardRef.current;
        if (!drag || drag.pointerId !== e.pointerId || !el) return;
        const dy = e.clientY - drag.startY;
        const dampedY = dy < 0 ? dy * 0.18 : dy;
        const now = performance.now();
        const dt = Math.max(0.008, (now - drag.lastT) / 1000);
        drag.vy = (e.clientY - drag.lastY) / dt;
        drag.lastY = e.clientY;
        drag.lastT = now;
        offsetYRef.current = dampedY;
        el.style.transform = `translate3d(-50%, ${dampedY.toFixed(1)}px, 0)`;
        el.style.opacity = `${Math.max(0.25, 1 - Math.max(0, dampedY) / 96).toFixed(3)}`;
      }}
      onPointerUp={(e) => {
        const drag = dragRef.current;
        if (!drag || drag.pointerId !== e.pointerId) return;
        if (e.currentTarget.hasPointerCapture(e.pointerId)) {
          e.currentTarget.releasePointerCapture(e.pointerId);
        }
        const dy = offsetYRef.current;
        const vy = drag.vy;
        dragRef.current = null;
        if (dy > 42 || vy > 380) {
          dismiss();
        } else {
          snapBack();
        }
      }}
    >
      <div className="swipe-toast-body">
        <span className="swipe-toast-icon" aria-hidden="true">
          {icon ?? defaultIcon}
        </span>
        <div className="swipe-toast-text">
          <div className="swipe-toast-title">{title}</div>
          {description && <div className="swipe-toast-desc">{description}</div>}
        </div>
        {onUndo && (
          <button
            type="button"
            className="swipe-toast-undo"
            onClick={() => {
              onUndo();
              dismiss();
            }}
          >
            <Undo2 size={12} />
            <span>{undoLabel}</span>
          </button>
        )}
        <button
          type="button"
          className="swipe-toast-close"
          onClick={dismiss}
          aria-label="Dismiss notification"
        >
          <X size={13} />
        </button>
      </div>
      {fuse !== "none" && duration > 0 && (
        <div className={`swipe-toast-fuse-track is-${fuse}`}>
          <div ref={fuseRef} className="swipe-toast-fuse-fill" />
        </div>
      )}
    </div>
  );
}
