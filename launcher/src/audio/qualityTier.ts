import type { StreamPlaybackInfo } from "../types";

export type AudioTierLabel = "Hi-Res Lossless" | "Lossless" | "Offline" | "HQ" | "Standard";

/**
 * Returns the canonical audio quality badge label from verified stream metadata.
 * Live state is shown on the transport/seek bar, so the quality pill always reflects the fetched audio tier.
 */
export function formatAudioTierLabel(stream: StreamPlaybackInfo): AudioTierLabel {
  if (stream.lossless) {
    return (stream.sample_rate_hz ?? 0) > 48_000 ? "Hi-Res Lossless" : "Lossless";
  }
  if (stream.offline) return "Offline";
  return stream.bitrate_kbps >= 256 ? "HQ" : "Standard";
}
