export const EQ_FREQUENCIES = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000] as const;

export const EQ_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  Acoustic: [2, 2, 1, 0, 1, 1, 2, 3, 2, 1],
  "Bass Boost": [6, 5, 4, 2, 0, 0, 0, 0, 1, 1],
  Vocal: [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1],
  Electronic: [4, 3, 1, 0, -2, 0, 2, 3, 4, 4],
  "Late Night": [3, 2, 1, 0, -1, -1, 0, 1, 2, 2],
};

/**
 * WebAudio + HTMLAudio playback pipeline with 10-band Graphic EQ, loudness normalization gain,
 * variable playback speed, smooth fade-out transitions, and MediaSession integration.
 */
export class SonoraAudioEngine {
  private audio: HTMLAudioElement;
  private ctx: AudioContext | null = null;
  private filters: BiquadFilterNode[] = [];
  private gainNode: GainNode | null = null;
  private compressor: DynamicsCompressorNode | null = null;
  private sourceConnected = false;

  private volumeValue = 0.8;
  private eqBands = Array(10).fill(0);
  private normalize = true;
  private fadeTimer: number | null = null;

  constructor(callbacks: {
    onTimeUpdate: (currentSec: number, durationSec: number) => void;
    onEnded: () => void;
    onPlayState: (playing: boolean) => void;
    onError: (msg: string) => void;
  }) {
    this.audio = new Audio();
    this.audio.crossOrigin = "anonymous";
    this.audio.preload = "auto";

    this.audio.addEventListener("timeupdate", () => {
      callbacks.onTimeUpdate(this.audio.currentTime || 0, this.audio.duration || 0);
    });
    this.audio.addEventListener("durationchange", () => {
      callbacks.onTimeUpdate(this.audio.currentTime || 0, this.audio.duration || 0);
    });
    this.audio.addEventListener("ended", () => {
      callbacks.onEnded();
    });
    this.audio.addEventListener("play", () => callbacks.onPlayState(true));
    this.audio.addEventListener("pause", () => callbacks.onPlayState(false));
    this.audio.addEventListener("error", () => {
      callbacks.onError("Audio stream unavailable; retrying next source");
    });
  }

  private ensureGraph() {
    if (this.sourceConnected) return;
    const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;

    this.ctx = new AudioCtx();
    const src = this.ctx.createMediaElementSource(this.audio);

    this.filters = EQ_FREQUENCIES.map((freq, idx) => {
      const f = this.ctx!.createBiquadFilter();
      f.type = idx === 0 ? "lowshelf" : idx === EQ_FREQUENCIES.length - 1 ? "highshelf" : "peaking";
      f.frequency.value = freq;
      f.Q.value = 1.2;
      f.gain.value = this.eqBands[idx] ?? 0;
      return f;
    });

    this.compressor = this.ctx.createDynamicsCompressor();
    this.compressor.threshold.value = this.normalize ? -16 : 0;
    this.compressor.knee.value = 18;
    this.compressor.ratio.value = this.normalize ? 3.5 : 1;
    this.compressor.attack.value = 0.004;
    this.compressor.release.value = 0.2;

    this.gainNode = this.ctx.createGain();
    this.gainNode.gain.value = this.volumeValue;

    let head: AudioNode = src;
    for (const f of this.filters) {
      head.connect(f);
      head = f;
    }
    head.connect(this.compressor);
    this.compressor.connect(this.gainNode);
    this.gainNode.connect(this.ctx.destination);
    this.sourceConnected = true;
  }

  async loadAndPlay(url: string, speed = 1.0) {
    this.clearFade();
    try {
      this.ensureGraph();
      if (this.ctx?.state === "suspended") {
        await this.ctx.resume();
      }
    } catch {
      // Fallback to direct HTMLAudio output if WebAudio refuses cross-origin stream
    }
    this.audio.src = url;
    this.audio.playbackRate = speed;
    this.audio.volume = this.sourceConnected ? 1 : this.volumeValue;
    await this.audio.play();
  }

  async play() {
    this.clearFade();
    if (this.ctx?.state === "suspended") {
      await this.ctx.resume();
    }
    await this.audio.play();
  }

  pause() {
    this.audio.pause();
  }

  seek(seconds: number) {
    if (!Number.isFinite(seconds) || seconds < 0) return;
    if (Number.isFinite(this.audio.duration) && this.audio.duration > 0) {
      this.audio.currentTime = Math.min(seconds, this.audio.duration - 0.1);
    } else {
      this.audio.currentTime = seconds;
    }
  }

  setVolume(vol01: number) {
    this.volumeValue = Math.max(0, Math.min(1, vol01));
    if (this.gainNode && this.ctx) {
      this.gainNode.gain.setTargetAtTime(this.volumeValue, this.ctx.currentTime, 0.02);
      this.audio.volume = 1;
    } else {
      this.audio.volume = this.volumeValue;
    }
  }

  setSpeed(rate: number) {
    this.audio.playbackRate = Math.max(0.5, Math.min(2.0, rate));
  }

  setEqualizer(bands: number[]) {
    this.eqBands = bands.slice(0, 10);
    if (!this.ctx) return;
    this.filters.forEach((f, idx) => {
      f.gain.setTargetAtTime(this.eqBands[idx] ?? 0, this.ctx!.currentTime, 0.03);
    });
  }

  setNormalize(enabled: boolean) {
    this.normalize = enabled;
    if (!this.compressor || !this.ctx) return;
    this.compressor.threshold.setTargetAtTime(enabled ? -16 : 0, this.ctx.currentTime, 0.04);
    this.compressor.ratio.setTargetAtTime(enabled ? 3.5 : 1, this.ctx.currentTime, 0.04);
  }

  fadeOutAndPause(durationMs = 1800) {
    this.clearFade();
    const startVol = this.volumeValue;
    const steps = 18;
    let step = 0;
    this.fadeTimer = window.setInterval(() => {
      step++;
      const frac = Math.max(0, 1 - step / steps);
      this.setVolume(startVol * frac);
      if (step >= steps) {
        this.clearFade();
        this.pause();
        this.setVolume(startVol);
      }
    }, Math.max(25, Math.floor(durationMs / steps)));
  }

  private clearFade() {
    if (this.fadeTimer !== null) {
      window.clearInterval(this.fadeTimer);
      this.fadeTimer = null;
    }
  }

  destroy() {
    this.clearFade();
    this.audio.pause();
    this.audio.src = "";
    this.ctx?.close().catch(() => {});
  }
}

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
  const total = Math.floor(seconds);
  const mins = Math.floor(total / 60);
  const secs = total % 60;
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

/** Extracts a quiet dominant tint from cover artwork for ambient background washes. */
export function extractArtworkAccent(url: string): Promise<string | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      try {
        const canvas = document.createElement("canvas");
        canvas.width = 8;
        canvas.height = 8;
        const ctx = canvas.getContext("2d");
        if (!ctx) return resolve(null);
        ctx.drawImage(img, 0, 0, 8, 8);
        const data = ctx.getImageData(0, 0, 8, 8).data;
        let r = 0, g = 0, b = 0, weightSum = 0;
        for (let i = 0; i < data.length; i += 4) {
          const cr = data[i], cg = data[i + 1], cb = data[i + 2];
          const max = Math.max(cr, cg, cb);
          const min = Math.min(cr, cg, cb);
          const sat = max === 0 ? 0 : (max - min) / max;
          const w = 0.25 + sat * 2.0;
          r += cr * w;
          g += cg * w;
          b += cb * w;
          weightSum += w;
        }
        if (weightSum === 0) return resolve(null);
        const hr = Math.round(r / weightSum).toString(16).padStart(2, "0");
        const hg = Math.round(g / weightSum).toString(16).padStart(2, "0");
        const hb = Math.round(b / weightSum).toString(16).padStart(2, "0");
        resolve(`#${hr}${hg}${hb}`);
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
}
