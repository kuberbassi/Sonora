import React, { useEffect, useId, useRef, useState } from "react";
import { Check, ListPlus, RotateCcw } from "lucide-react";

const LINE = [{ transform: "scaleX(1)" }, { transform: "scaleX(0)" }];
const OUTLINE = [{ strokeDashoffset: 0 }, { strokeDashoffset: -1 }];
const SIZES = {
  xs: { height: 26, font: 12, icon: 13, px: 10 },
  sm: { height: 30, font: 12, icon: 13, px: 12 },
  md: { height: 34, font: 13, icon: 14, px: 14 },
} as const;

export interface FuseButtonProps {
  label?: string;
  undoLabel?: string;
  doneLabel?: string;
  icon?: React.ReactNode;
  fuseColor?: string;
  size?: "xs" | "sm" | "md";
  radius?: number;
  undoWindow?: number;
  fuse?: "outline" | "bottom" | "top";
  fuseThickness?: number;
  commitOn?: "press" | "fuseEnd";
  pauseOnHover?: boolean;
  settle?: "reset" | "stay";
  initialPhase?: "idle" | "armed" | "settled";
  disabled?: boolean;
  onCommit?: (source: "press" | "fuseEnd") => void;
  onUndo?: () => void;
  onFuseEnd?: () => void;
  className?: string;
}

/**
 * Timed-undo action button (`@react-bits/FuseButton-JS-CSS`) with burning rim or bottom
 * fuse countdown and pause-on-hover protection.
 */
export const FuseButton: React.FC<FuseButtonProps> = ({
  label = "Add",
  undoLabel = "Undo",
  doneLabel = "Added",
  icon,
  fuseColor = "#f5a524",
  size = "sm",
  radius = 999,
  undoWindow = 3800,
  fuse = "outline",
  fuseThickness = 1.5,
  commitOn = "press",
  pauseOnHover = true,
  settle = "reset",
  initialPhase = "idle",
  disabled = false,
  onCommit,
  onUndo,
  onFuseEnd,
  className = "",
}) => {
  const [phase, setPhase] = useState<"idle" | "armed" | "settled">(initialPhase);
  const [instant, setInstant] = useState(false);
  const rootRef = useRef<HTMLSpanElement | null>(null);
  const idleRef = useRef<HTMLButtonElement | null>(null);
  const undoRef = useRef<HTMLButtonElement | null>(null);
  const lineRef = useRef<HTMLElement | null>(null);
  const rimRef = useRef<SVGRectElement | null>(null);
  const anim = useRef<Animation | null>(null);
  const pause = useRef({ hover: false, hidden: false, canHoverPause: false });
  const lastInput = useRef<"pointer" | "keyboard">("pointer");
  const windowRef = useRef(undoWindow);
  const latest = useRef({ onCommit, onUndo, onFuseEnd, commitOn, settle });
  latest.current = { onCommit, onUndo, onFuseEnd, commitOn, settle };
  const statusId = useId();
  const preset = SIZES[size] ?? SIZES.sm;

  const syncPlayState = () => {
    const a = anim.current;
    if (!a) return;
    const { hover, hidden } = pause.current;
    if (hover || hidden) {
      if (a.playState === "running") a.pause();
    } else if (a.playState === "paused") {
      a.play();
    }
  };

  const light = (from = 0) => {
    const el = fuse === "outline" ? rimRef.current : lineRef.current;
    if (!el) return;
    anim.current?.cancel();
    const a = el.animate(fuse === "outline" ? OUTLINE : LINE, {
      duration: windowRef.current,
      easing: "linear",
      fill: "forwards",
    });
    if (from) a.currentTime = from;
    a.onfinish = () => {
      const l = latest.current;
      l.onFuseEnd?.();
      if (l.commitOn === "fuseEnd") l.onCommit?.("fuseEnd");
      lastInput.current = "pointer";
      setInstant(false);
      setPhase(l.settle === "stay" ? "settled" : "idle");
    };
    anim.current = a;
    syncPlayState();
  };

  const arm = () => {
    if (disabled || phase !== "idle") return;
    windowRef.current = undoWindow;
    pause.current.canHoverPause = false;
    pause.current.hover = false;
    if (commitOn === "press") onCommit?.("press");
    setInstant(lastInput.current === "keyboard");
    setPhase("armed");
    requestAnimationFrame(() => light());
  };

  const undo = (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (phase !== "armed") return;
    const a = anim.current;
    if (a) {
      a.onfinish = null;
      a.pause();
    }
    onUndo?.();
    setInstant(lastInput.current === "keyboard");
    setPhase("idle");
  };

  useEffect(() => {
    if (initialPhase === "armed") {
      pause.current.canHoverPause = true;
      light();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialPhase]);

  useEffect(() => {
    const onVisibility = () => {
      pause.current.hidden = document.hidden;
      syncPlayState();
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      anim.current?.cancel();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handlePointerDown = (e: React.PointerEvent<HTMLSpanElement>) => {
    lastInput.current = "pointer";
    const pressable = phase === "armed" || (phase === "idle" && !disabled);
    if (e.button === 0 && pressable && rootRef.current) rootRef.current.dataset.pressed = "";
  };
  const release = () => {
    if (rootRef.current) delete rootRef.current.dataset.pressed;
  };

  const actionIcon = icon ?? <ListPlus size={preset.icon} />;
  const line = <i ref={lineRef} className="fuse-button__fuse" aria-hidden="true" />;

  return (
    <span
      ref={rootRef}
      className={`fuse-button${className ? ` ${className}` : ""}`}
      data-phase={phase}
      data-fuse={fuse}
      data-instant={instant ? "" : undefined}
      style={
        {
          "--fb-fuse": fuseColor,
          "--fb-fuse-h": `${fuseThickness}px`,
          "--fb-radius": `${radius}px`,
          "--fb-h": `${preset.height}px`,
          "--fb-fs": `${preset.font}px`,
          "--fb-icon": `${preset.icon}px`,
          "--fb-px": `${preset.px}px`,
        } as React.CSSProperties
      }
      onPointerDown={handlePointerDown}
      onPointerUp={release}
      onPointerCancel={release}
      onPointerEnter={(e) => {
        if (pauseOnHover && e.pointerType === "mouse" && pause.current.canHoverPause) {
          pause.current.hover = true;
          syncPlayState();
        }
      }}
      onPointerLeave={(e) => {
        release();
        if (e.pointerType !== "mouse") return;
        pause.current.canHoverPause = true;
        pause.current.hover = false;
        syncPlayState();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") lastInput.current = "keyboard";
        if (e.key === "Escape" && phase === "armed") {
          e.preventDefault();
          lastInput.current = "keyboard";
          undo();
        }
      }}
    >
      <button
        ref={idleRef}
        type="button"
        className="fuse-button__face fuse-button__idle"
        disabled={disabled}
        tabIndex={phase === "idle" ? 0 : -1}
        onClick={(e) => {
          e.stopPropagation();
          arm();
        }}
      >
        <span className="fuse-button__icon" aria-hidden="true">
          {actionIcon}
        </span>
        <span>{label}</span>
      </button>
      <button
        ref={undoRef}
        type="button"
        className="fuse-button__face fuse-button__undo"
        aria-describedby={statusId}
        tabIndex={phase === "armed" ? 0 : -1}
        onClick={undo}
      >
        <span className="fuse-button__icon fuse-button__icon--undo" aria-hidden="true">
          <RotateCcw size={preset.icon} />
        </span>
        <span>{undoLabel}</span>
        {fuse !== "outline" ? line : null}
      </button>
      <span className="fuse-button__face fuse-button__settled">
        <span className="fuse-button__icon" aria-hidden="true">
          <Check size={preset.icon} />
        </span>
        <span>{doneLabel}</span>
      </span>
      {fuse === "outline" ? (
        <svg className="fuse-button__rim" aria-hidden="true">
          <rect ref={rimRef} pathLength={1} />
        </svg>
      ) : null}
      <span className="fuse-button__status" id={statusId} role="status" aria-live="polite">
        {phase === "idle" ? "" : doneLabel}
      </span>
    </span>
  );
};
