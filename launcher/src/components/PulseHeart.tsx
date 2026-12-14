import { useEffect, useRef, type MouseEvent } from "react";

export interface PulseHeartProps {
  liked: boolean;
  onToggle: () => void;
  count?: number;
  showCount?: boolean;
  size?: number;
  compactInline?: boolean;
  likedColor?: string;
  idleColor?: string;
  disabled?: boolean;
  label?: string;
  title?: string;
  className?: string;
}

function swellOf(t: number, overshoot = 1.7): number {
  const c3 = overshoot + 1;
  return 1 + c3 * Math.pow(t - 1, 3) + overshoot * Math.pow(t - 1, 2);
}

const HEART_PATH =
  "M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5";

export function PulseHeart({
  liked,
  onToggle,
  count,
  showCount = false,
  size = 16,
  compactInline = true,
  likedColor = "#ff4d6d",
  idleColor = "currentColor",
  disabled = false,
  label,
  title,
  className = "",
}: PulseHeartProps) {
  const glyphRef = useRef<SVGGElement | null>(null);
  const animRef = useRef<number | null>(null);
  const prevLikedRef = useRef(liked);

  useEffect(() => {
    const wasLiked = prevLikedRef.current;
    prevLikedRef.current = liked;
    if (wasLiked === liked) return;

    const g = glyphRef.current;
    if (!g) return;
    if (animRef.current !== null) {
      cancelAnimationFrame(animRef.current);
      animRef.current = null;
    }

    const duration = liked ? 390 : 250;
    const t0 = performance.now();

    const frame = (now: number) => {
      const p = Math.min(1, (now - t0) / duration);
      if (liked) {
        let scale = 1;
        if (p < 0.34) {
          const k = p / 0.34;
          scale = 1 - 0.84 * (k * k);
        } else {
          const k = (p - 0.34) / 0.66;
          scale = 0.16 + 0.84 * swellOf(k, 1.75);
        }
        g.setAttribute("transform", `translate(12 12) scale(${scale.toFixed(3)}) translate(-12 -12)`);
      } else {
        const dip = Math.sin(p * Math.PI);
        const scale = 1 - 0.18 * dip;
        g.setAttribute("transform", `translate(12 12) scale(${scale.toFixed(3)}) translate(-12 -12)`);
      }

      if (p < 1) {
        animRef.current = requestAnimationFrame(frame);
      } else {
        g.setAttribute("transform", "");
        animRef.current = null;
      }
    };

    animRef.current = requestAnimationFrame(frame);
    return () => {
      if (animRef.current !== null) {
        cancelAnimationFrame(animRef.current);
        animRef.current = null;
      }
    };
  }, [liked]);

  const handleClick = (e: MouseEvent<HTMLButtonElement>) => {
    e.stopPropagation();
    if (!disabled) {
      onToggle();
    }
  };

  return (
    <button
      type="button"
      className={`pulse-heart ${compactInline ? "is-inline" : "is-pill"} ${
        liked ? "is-liked" : ""
      } ${className}`}
      style={{ color: liked ? likedColor : idleColor }}
      onClick={handleClick}
      disabled={disabled}
      aria-pressed={liked}
      aria-label={label || (liked ? "Remove from liked songs" : "Add to liked songs")}
      title={title ?? (liked ? "Remove from liked songs" : "Like")}
    >
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        className="pulse-heart-svg"
        aria-hidden="true"
      >
        <g ref={glyphRef}>
          <path
            d={HEART_PATH}
            fill={liked ? likedColor : "none"}
            stroke={liked ? likedColor : idleColor}
            strokeWidth={liked ? 1.85 : 1.75}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </g>
      </svg>
      {showCount && typeof count === "number" && (
        <span className="pulse-heart-count">{count.toLocaleString()}</span>
      )}
    </button>
  );
}
