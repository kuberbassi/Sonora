/** Android's history threshold uses time heard, not the playback position. */
export function shouldReportYouTubePlay(videoId: string, heardMs: number, durationMs: number): boolean {
  if (videoId.startsWith("local_") || !/^[A-Za-z0-9_-]{11}$/.test(videoId) || !Number.isFinite(heardMs) || heardMs < 0) return false;
  const thresholdMs = Number.isFinite(durationMs) && durationMs > 0
    ? Math.min(30_000, durationMs / 2)
    : 30_000;
  return heardMs >= thresholdMs;
}
