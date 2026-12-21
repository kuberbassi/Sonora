/**
 * Computes a high-contrast artwork-derived ink color and a subtle deep card wash
 * from an extracted hex color so titles stay crisp white/black and secondary text
 * (artist names, timestamps, wavy seek bar) stays legible at >= 4.5:1 contrast.
 */
function parseHex(hex: string): [number, number, number] | null {
  const clean = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return null;
  const n = parseInt(clean, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function toHex(r: number, g: number, b: number): string {
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0");
  return `#${c(r)}${c(g)}${c(b)}`;
}

function mix(a: [number, number, number], b: [number, number, number], t: number): [number, number, number] {
  return [
    a[0] + (b[0] - a[0]) * t,
    a[1] + (b[1] - a[1]) * t,
    a[2] + (b[2] - a[2]) * t,
  ];
}

function relativeLuminance([r, g, b]: [number, number, number]): number {
  const lin = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

export function deriveArtworkContrast(
  hex: string | null | undefined,
  isDark: boolean
): { ink: string; wash: string } | null {
  if (!hex) return null;
  const rgb = parseHex(hex);
  if (!rgb) return null;

  if (isDark) {
    // Lift artwork color until it reads sharply against dark charcoal glass (>= ~6.5:1 on #141210).
    let lifted = mix(rgb, [255, 248, 245], 0.42);
    let guard = 0;
    while (relativeLuminance(lifted) < 0.48 && guard < 8) {
      lifted = mix(lifted, [255, 250, 248], 0.22);
      guard += 1;
    }
    const deep = mix(rgb, [16, 13, 12], 0.84);
    return {
      ink: toHex(lifted[0], lifted[1], lifted[2]),
      wash: `rgba(${Math.round(deep[0])}, ${Math.round(deep[1])}, ${Math.round(deep[2])}, 0.72)`,
    };
  }

  let deepened = mix(rgb, [18, 16, 18], 0.35);
  let guard = 0;
  while (relativeLuminance(deepened) > 0.14 && guard < 8) {
    deepened = mix(deepened, [14, 14, 18], 0.25);
    guard += 1;
  }
  const soft = mix(rgb, [250, 250, 252], 0.86);
  return {
    ink: toHex(deepened[0], deepened[1], deepened[2]),
    wash: `rgba(${Math.round(soft[0])}, ${Math.round(soft[1])}, ${Math.round(soft[2])}, 0.78)`,
  };
}
