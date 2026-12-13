import type { NormalizationLevel } from "../types";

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
 * WebAudio + HTMLAudio playback pipeline with 10-band Graphic EQ, Quiet/Normal/Loud
 * loudness normalization, real-time FFT spectrum analyser, smooth crossfade ramps,
 * variable playback speed, and automatic direct-HTMLAudio fallback if WebAudio CORS blocks a stream.
 */
export class SonoraAudioEngine {
  private primaryAudio: HTMLAudioElement;
  private directAudio: HTMLAudioElement;
  private usingDirect = false;
  private switching = false;

  private ctx: AudioContext | null = null;
  private filters: BiquadFilterNode[] = [];
  private gainNode: GainNode | null = null;
  private makeupGain: GainNode | null = null;
  private compressor: DynamicsCompressorNode | null = null;
  private analyser: AnalyserNode | null = null;
  private sourceConnected = false;

  private volumeValue = 0.8;
  private speedValue = 1.0;
  private eqEnabled = true;
  private eqBands = Array(10).fill(0);
  private normalize = true;
  private normLevel: NormalizationLevel = "Normal";
  private crossfadeMs = 0;
  private fadeTimer: number | null = null;

  constructor(callbacks: {
    onTimeUpdate: (currentSec: number, durationSec: number) => void;
    onEnded: () => void;
    onPlayState: (playing: boolean) => void;
    onError: (msg: string) => void;
  }) {
    this.primaryAudio = new Audio();
    this.primaryAudio.crossOrigin = "anonymous";
    this.primaryAudio.preload = "auto";

    this.directAudio = new Audio();
    this.directAudio.preload = "auto";

    const attachEvents = (el: HTMLAudioElement, isDirect: boolean) => {
      el.addEventListener("timeupdate", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        callbacks.onTimeUpdate(el.currentTime || 0, el.duration || 0);
      });
      el.addEventListener("durationchange", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        callbacks.onTimeUpdate(el.currentTime || 0, el.duration || 0);
      });
      el.addEventListener("ended", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        callbacks.onEnded();
      });
      el.addEventListener("play", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        callbacks.onPlayState(true);
      });
      el.addEventListener("pause", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        callbacks.onPlayState(false);
      });
      el.addEventListener("error", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        if (!el.getAttribute("src")) return;
        callbacks.onError("Audio stream unavailable; retrying next source");
      });
    };

    attachEvents(this.primaryAudio, false);
    attachEvents(this.directAudio, true);
  }

  private get activeAudio(): HTMLAudioElement {
    return this.usingDirect ? this.directAudio : this.primaryAudio;
  }

  private ensureGraph() {
    if (this.sourceConnected) return;
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;

    this.ctx = new AudioCtx();
    const src = this.ctx.createMediaElementSource(this.primaryAudio);

    this.filters = EQ_FREQUENCIES.map((freq, idx) => {
      const f = this.ctx!.createBiquadFilter();
      f.type =
        idx === 0 ? "lowshelf" : idx === EQ_FREQUENCIES.length - 1 ? "highshelf" : "peaking";
      f.frequency.value = freq;
      f.Q.value = 1.2;
      f.gain.value = this.eqEnabled ? this.eqBands[idx] ?? 0 : 0;
      return f;
    });

    this.compressor = this.ctx.createDynamicsCompressor();
    this.compressor.knee.value = 18;
    this.compressor.attack.value = 0.004;
    this.compressor.release.value = 0.2;

    this.makeupGain = this.ctx.createGain();
    this.applyNormalizationParams();

    this.analyser = this.ctx.createAnalyser();
    this.analyser.fftSize = 128;
    this.analyser.smoothingTimeConstant = 0.82;

    this.gainNode = this.ctx.createGain();
    this.gainNode.gain.value = this.volumeValue;

    let head: AudioNode = src;
    for (const f of this.filters) {
      head.connect(f);
      head = f;
    }
    head.connect(this.compressor);
    this.compressor.connect(this.makeupGain);
    this.makeupGain.connect(this.analyser);
    this.analyser.connect(this.gainNode);
    this.gainNode.connect(this.ctx.destination);
    this.sourceConnected = true;
  }

  private applyNormalizationParams() {
    if (!this.compressor || !this.makeupGain || !this.ctx) return;
    const now = this.ctx.currentTime;
    if (!this.normalize) {
      this.compressor.threshold.setTargetAtTime(0, now, 0.04);
      this.compressor.ratio.setTargetAtTime(1, now, 0.04);
      this.makeupGain.gain.setTargetAtTime(1, now, 0.04);
      return;
    }
    const preset =
      this.normLevel === "Quiet"
        ? { threshold: -22, ratio: 4.0, makeup: 0.82 }
        : this.normLevel === "Loud"
        ? { threshold: -11, ratio: 4.5, makeup: 1.22 }
        : { threshold: -16, ratio: 3.5, makeup: 1.0 };
    this.compressor.threshold.setTargetAtTime(preset.threshold, now, 0.04);
    this.compressor.ratio.setTargetAtTime(preset.ratio, now, 0.04);
    this.makeupGain.gain.setTargetAtTime(preset.makeup, now, 0.04);
  }

  async loadAndPlay(url: string, speed = 1.0) {
    this.clearFade();
    this.speedValue = speed;
    this.switching = true;

    // Reset both elements cleanly without triggering spurious error events
    this.primaryAudio.pause();
    this.directAudio.pause();
    this.directAudio.removeAttribute("src");
    this.usingDirect = false;

    try {
      this.ensureGraph();
      if (this.ctx?.state === "suspended") {
        await this.ctx.resume();
      }
    } catch {
      // Fallback safely below if WebAudio fails
    }

    this.primaryAudio.src = url;
    this.primaryAudio.playbackRate = speed;

    if (this.sourceConnected && this.gainNode && this.ctx && this.crossfadeMs >= 500) {
      const rampSec = Math.min(12, this.crossfadeMs / 1000);
      const now = this.ctx.currentTime;
      this.gainNode.gain.cancelScheduledValues(now);
      this.gainNode.gain.setValueAtTime(0.02 * this.volumeValue, now);
      this.gainNode.gain.linearRampToValueAtTime(this.volumeValue, now + rampSec * 0.65);
      this.primaryAudio.volume = 1;
    } else {
      this.primaryAudio.volume = this.sourceConnected ? 1 : this.volumeValue;
      if (this.gainNode && this.ctx) {
        this.gainNode.gain.setValueAtTime(this.volumeValue, this.ctx.currentTime);
      }
    }

    this.switching = false;
    try {
      await this.primaryAudio.play();
    } catch (err) {
      if ((err as { name?: string })?.name === "AbortError") {
        throw err;
      }
      // Automatic direct HTMLAudio fallback (bypasses crossOrigin CORS taint if primary fails)
      this.switching = true;
      this.primaryAudio.pause();
      this.primaryAudio.removeAttribute("src");
      this.usingDirect = true;
      this.directAudio.src = url;
      this.directAudio.playbackRate = this.speedValue;
      this.directAudio.volume = this.volumeValue;
      this.switching = false;
      await this.directAudio.play();
    }
  }

  async play() {
    this.clearFade();
    if (!this.usingDirect && this.ctx?.state === "suspended") {
      await this.ctx.resume();
    }
    await this.activeAudio.play();
  }

  pause() {
    this.activeAudio.pause();
  }

  seek(seconds: number) {
    if (!Number.isFinite(seconds) || seconds < 0) return;
    const el = this.activeAudio;
    if (Number.isFinite(el.duration) && el.duration > 0) {
      el.currentTime = Math.min(seconds, el.duration - 0.1);
    } else {
      el.currentTime = seconds;
    }
  }

  getPreciseTimeMs(): number {
    return (this.activeAudio.currentTime || 0) * 1000;
  }

  isPlaying(): boolean {
    const el = this.activeAudio;
    return !el.paused && !el.ended;
  }

  readFrequencyBars(target: Uint8Array<ArrayBuffer>): boolean {
    if (this.usingDirect || !this.analyser || this.primaryAudio.paused) return false;
    this.analyser.getByteFrequencyData(target);
    return true;
  }

  setVolume(vol01: number) {
    this.volumeValue = Math.max(0, Math.min(1, vol01));
    if (this.gainNode && this.ctx && !this.usingDirect) {
      this.gainNode.gain.setTargetAtTime(this.volumeValue, this.ctx.currentTime, 0.02);
      this.primaryAudio.volume = 1;
    } else {
      this.activeAudio.volume = this.volumeValue;
    }
  }

  setSpeed(rate: number) {
    this.speedValue = Math.max(0.5, Math.min(2.0, rate));
    this.primaryAudio.playbackRate = this.speedValue;
    this.directAudio.playbackRate = this.speedValue;
  }

  setCrossfadeMs(ms: number) {
    this.crossfadeMs = Math.max(0, Math.min(12_000, ms));
  }

  setEqualizer(bands: number[]) {
    this.eqBands = bands.slice(0, 10);
    if (!this.ctx) return;
    this.filters.forEach((f, idx) => {
      const targetGain = this.eqEnabled ? this.eqBands[idx] ?? 0 : 0;
      f.gain.setTargetAtTime(targetGain, this.ctx!.currentTime, 0.03);
    });
  }

  setEqEnabled(enabled: boolean) {
    this.eqEnabled = enabled;
    if (!this.ctx) return;
    this.filters.forEach((f, idx) => {
      const targetGain = enabled ? this.eqBands[idx] ?? 0 : 0;
      f.gain.setTargetAtTime(targetGain, this.ctx!.currentTime, 0.03);
    });
  }

  setNormalization(enabled: boolean, level: NormalizationLevel = "Normal") {
    this.normalize = enabled;
    this.normLevel = level;
    this.applyNormalizationParams();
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
    this.primaryAudio.pause();
    this.primaryAudio.removeAttribute("src");
    this.directAudio.pause();
    this.directAudio.removeAttribute("src");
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
        let r = 0,
          g = 0,
          b = 0,
          weightSum = 0;
        for (let i = 0; i < data.length; i += 4) {
          const cr = data[i],
            cg = data[i + 1],
            cb = data[i + 2];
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
        const hr = Math.round(r / weightSum)
          .toString(16)
          .padStart(2, "0");
        const hg = Math.round(g / weightSum)
          .toString(16)
          .padStart(2, "0");
        const hb = Math.round(b / weightSum)
          .toString(16)
          .padStart(2, "0");
        resolve(`#${hr}${hg}${hb}`);
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
}
