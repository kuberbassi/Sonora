import React from "react";

/**
 * Rounded double-triangle Previous (<<) glyph matching hardware/Apple Music transport styling.
 */
export const TransportPrevGlyph: React.FC<{ size?: number }> = ({ size = 19 }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="currentColor"
    aria-hidden="true"
    style={{ display: "block", flexShrink: 0 }}
  >
    <path d="M11.15 5.64c.72-.52 1.73 0 1.73.89v10.94c0 .89-1.01 1.41-1.73.89l-7.52-5.47a1.1 1.1 0 0 1 0-1.78l7.52-5.47Z" />
    <path d="M20.38 5.64c.72-.52 1.73 0 1.73.89v10.94c0 .89-1.01 1.41-1.73.89l-7.52-5.47a1.1 1.1 0 0 1 0-1.78l7.52-5.47Z" />
  </svg>
);

/**
 * Rounded double-triangle Next (>>) glyph matching hardware/Apple Music transport styling.
 */
export const TransportNextGlyph: React.FC<{ size?: number }> = ({ size = 19 }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="currentColor"
    aria-hidden="true"
    style={{ display: "block", flexShrink: 0 }}
  >
    <path d="M12.85 5.64c-.72-.52-1.73 0-1.73.89v10.94c0 .89 1.01 1.41 1.73.89l7.52-5.47a1.1 1.1 0 0 0 0-1.78l-7.52-5.47Z" />
    <path d="M3.62 5.64c-.72-.52-1.73 0-1.73.89v10.94c0 .89 1.01 1.41 1.73.89l7.52-5.47a1.1 1.1 0 0 0 0-1.78l-7.52-5.47Z" />
  </svg>
);

/**
 * Rounded twin-capsule Pause (||) glyph matching hardware/Apple Music transport styling.
 */
export const TransportPauseGlyph: React.FC<{ size?: number }> = ({ size = 19 }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="currentColor"
    aria-hidden="true"
    style={{ display: "block", flexShrink: 0 }}
  >
    <rect x="6" y="4.5" width="4.4" height="15" rx="1.8" />
    <rect x="13.6" y="4.5" width="4.4" height="15" rx="1.8" />
  </svg>
);

/**
 * Rounded Play triangle glyph paired with the hardware transport capsules.
 */
export const TransportPlayGlyph: React.FC<{ size?: number }> = ({ size = 19 }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="currentColor"
    aria-hidden="true"
    style={{ display: "block", flexShrink: 0 }}
  >
    <path d="M7.35 4.86c-.9-.56-2.07.09-2.07 1.15v11.98c0 1.06 1.17 1.71 2.07 1.15l9.78-5.99a1.35 1.35 0 0 0 0-2.3L7.35 4.86Z" />
  </svg>
);

/**
 * Compact Apple Music Lossless-style double-wave mark.
 */
export const LosslessWaveMark: React.FC<{ size?: number }> = ({ size = 12 }) => (
  <svg
    width={size}
    height={Math.round(size * 0.78)}
    viewBox="0 0 18 14"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.75"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
    style={{ display: "block", flexShrink: 0 }}
  >
    <path d="M1.5 7c1.6-4.2 3.4-4.2 5 0s3.4 4.2 5 0 3.4-4.2 5 0" />
    <path d="M1.5 9.8c1.6-2.8 3.4-2.8 5 0s3.4 2.8 5 0 3.4-2.8 5 0" opacity="0.62" />
  </svg>
);

/**
 * 5-bar centered symmetric waveform visualizer (tall-medium-short-medium-tall, center-aligned).
 */
export const WaveformBars: React.FC<{
  playing?: boolean;
  size?: "sm" | "md";
  className?: string;
}> = ({ playing = true, size = "md", className = "" }) => (
  <span
    className={[
      "waveform-5",
      size === "sm" ? "is-sm" : "",
      playing ? "is-playing" : "is-paused",
      className,
    ]
      .filter(Boolean)
      .join(" ")}
    aria-hidden="true"
  >
    <span />
    <span />
    <span />
    <span />
    <span />
  </span>
);
