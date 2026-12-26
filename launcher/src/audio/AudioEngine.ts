import type { NormalizationLevel, SpatialMode } from "../types";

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
  private spatialDry: GainNode | null = null;
  private spatialCross: GainNode | null = null;
  private spatialRoom: GainNode | null = null;
  private orbitPanner: StereoPannerNode | null = null;
  private orbitTimer: number | null = null;
  private orbitPhase = 0;
  private analyser: AnalyserNode | null = null;
  private sourceConnected = false;

  private volumeValue = 0.8;
  private muted = false;
  private fadeMultiplier = 1.0;
  private speedValue = 1.0;
  private pitchLinked = true;
  private eqEnabled = true;
  private eqBands = Array(10).fill(0);
  private bassBoostDb = 0;
  private stereoWidth = 1.0;
  private reverbLevel = 0;
  private eightDSpeed: "Off" | "Slow" | "Medium" | "Fast" = "Off";
  private space3DSpeed: "Off" | "Slow" | "Medium" | "Fast" = "Off";
  private normalize = true;
  private normLevel: NormalizationLevel = "Normal";
  private trackLoudnessDb: number | null = null;
  private spatialMode: SpatialMode = "Off";
  private dacPassthrough = false;
  private crossfadeMs = 0;
  private fadeTimer: number | null = null;
  private loadGen = 0;
  private bufferingTimer: number | null = null;
  private clearBuffering: () => void = () => {};

  private gainFromLinear(vol01: number): number {
    const v = Math.max(0, Math.min(1, vol01));
    if (v <= 0.0005) return 0;
    if (Math.abs(v - 1.0) <= 0.0005) return 1.0;
    const knee = 0.04;
    const dbRange = 44.0;
    if (v < knee) {
      const kneeDb = (Math.pow(knee, 0.75) - 1.0) * dbRange;
      const kneeGain = Math.pow(10, kneeDb / 20.0);
      return (v / knee) * kneeGain;
    }
    const shaped = Math.pow(v, 0.75);
    const db = (shaped - 1.0) * dbRange;
    return Math.pow(10, db / 20.0);
  }

  private retryingDirect = false;

  constructor(callbacks: {
    onTimeUpdate: (currentSec: number, durationSec: number) => void;
    onEnded: () => void;
    onPlayState: (playing: boolean) => void;
    onBuffering?: (buffering: boolean) => void;
    onError: (msg: string) => void;
  }) {
    this.primaryAudio = new Audio();
    this.primaryAudio.crossOrigin = "anonymous";
    this.primaryAudio.preload = "auto";

    this.directAudio = new Audio();
    this.directAudio.preload = "auto";

    this.clearBuffering = () => {
      if (this.bufferingTimer !== null) window.clearTimeout(this.bufferingTimer);
      this.bufferingTimer = null;
      callbacks.onBuffering?.(false);
    };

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
        this.clearBuffering();
        callbacks.onEnded();
      });
      el.addEventListener("play", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        callbacks.onPlayState(true);
      });
      el.addEventListener("pause", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        this.clearBuffering();
        callbacks.onPlayState(false);
      });
      const bufferedAheadSec = (): number => {
        try {
          const cur = el.currentTime || 0;
          for (let i = 0; i < el.buffered.length; i += 1) {
            if (el.buffered.start(i) <= cur + 0.5 && el.buffered.end(i) >= cur) {
              return Math.max(0, el.buffered.end(i) - cur);
            }
          }
        } catch {
          // Ignore invalid buffered range reads during source transitions.
        }
        return 0;
      };
      const waiting = () => {
        if (this.usingDirect !== isDirect || this.switching || el.paused || el.readyState >= 3) return;
        // Keep playing smoothly through brief Wi-Fi drops while audio remains buffered ahead.
        if (bufferedAheadSec() > 1.5) return;
        callbacks.onBuffering?.(true);
        if (this.bufferingTimer !== null) return;
        const generation = this.loadGen;
        this.bufferingTimer = window.setTimeout(() => {
          this.bufferingTimer = null;
          if (
            generation === this.loadGen &&
            this.activeAudio === el &&
            !el.paused &&
            el.readyState < 3 &&
            bufferedAheadSec() <= 0.5
          ) {
            callbacks.onError("Audio stopped buffering; retrying the stream");
          }
        }, 22000);
      };
      el.addEventListener("waiting", waiting);
      el.addEventListener("stalled", waiting);
      el.addEventListener("playing", () => { if (this.activeAudio === el) this.clearBuffering(); });
      el.addEventListener("error", () => {
        if (this.usingDirect !== isDirect || this.switching) return;
        if (!isDirect && this.retryingDirect) return;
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

    this.ctx = new AudioCtx({ latencyHint: "playback" });
    const src = this.ctx.createMediaElementSource(this.primaryAudio);

    this.filters = EQ_FREQUENCIES.map((freq, idx) => {
      const f = this.ctx!.createBiquadFilter();
      f.type =
        idx === 0 ? "lowshelf" : idx === EQ_FREQUENCIES.length - 1 ? "highshelf" : "peaking";
      f.frequency.value = freq;
      f.Q.value = 1.2;
      f.gain.value = !this.dacPassthrough && this.eqEnabled ? this.eqBands[idx] ?? 0 : 0;
      return f;
    });

    this.compressor = this.ctx.createDynamicsCompressor();
    this.compressor.knee.value = 12;
    this.compressor.attack.value = 0.003;
    this.compressor.release.value = 0.18;

    this.makeupGain = this.ctx.createGain();
    this.applyNormalizationParams();

    // Spatial / binaural crossfeed & early-reflection convolution bus
    const spatialOut = this.ctx.createGain();
    this.spatialDry = this.ctx.createGain();
    this.spatialCross = this.ctx.createGain();
    this.spatialRoom = this.ctx.createGain();

    const splitter = this.ctx.createChannelSplitter(2);
    const merger = this.ctx.createChannelMerger(2);
    const crossDelayL = this.ctx.createDelay(0.02);
    const crossDelayR = this.ctx.createDelay(0.02);
    crossDelayL.delayTime.value = 0.00028;
    crossDelayR.delayTime.value = 0.00028;
    const crossFilterL = this.ctx.createBiquadFilter();
    const crossFilterR = this.ctx.createBiquadFilter();
    crossFilterL.type = "lowpass";
    crossFilterR.type = "lowpass";
    crossFilterL.frequency.value = 1800;
    crossFilterR.frequency.value = 1800;

    splitter.connect(crossDelayL, 0);
    crossDelayL.connect(crossFilterL);
    crossFilterL.connect(merger, 0, 1);

    splitter.connect(crossDelayR, 1);
    crossDelayR.connect(crossFilterR);
    crossFilterR.connect(merger, 0, 0);

    const convolver = this.ctx.createConvolver();
    convolver.buffer = this.buildRoomImpulse(this.ctx);

    this.analyser = this.ctx.createAnalyser();
    this.analyser.fftSize = 128;
    this.analyser.smoothingTimeConstant = 0.82;

    this.gainNode = this.ctx.createGain();
    this.gainNode.gain.value = this.gainFromLinear(this.volumeValue);

    let head: AudioNode = src;
    for (const f of this.filters) {
      head.connect(f);
      head = f;
    }
    head.connect(this.compressor);
    this.compressor.connect(this.makeupGain);

    this.makeupGain.connect(this.spatialDry);
    this.spatialDry.connect(spatialOut);

    this.makeupGain.connect(splitter);
    merger.connect(this.spatialCross);
    this.spatialCross.connect(spatialOut);

    this.makeupGain.connect(convolver);
    convolver.connect(this.spatialRoom);
    this.spatialRoom.connect(spatialOut);

    this.orbitPanner = this.ctx.createStereoPanner();
    this.orbitPanner.pan.value = 0;

    spatialOut.connect(this.orbitPanner);
    this.orbitPanner.connect(this.analyser);
    this.analyser.connect(this.gainNode);
    this.gainNode.connect(this.ctx.destination);
    this.applySpatialParams();
    this.updateOrbitLoop();
    this.sourceConnected = true;
  }

  private buildRoomImpulse(ctx: AudioContext): AudioBuffer {
    const rate = ctx.sampleRate;
    // Lush 2.4s stereo hall/plate tail so Slowed + reverb, Daycore, and Vaporwave sound rich and authentic
    const len = Math.floor(rate * 2.4);
    const buf = ctx.createBuffer(2, len, rate);
    const preDelay = Math.floor(rate * 0.018);
    for (let ch = 0; ch < 2; ch++) {
      const data = buf.getChannelData(ch);
      let lp = 0;
      for (let i = preDelay; i < len; i++) {
        const t = (i - preDelay) / (len - preDelay);
        const env = Math.pow(1 - t, 2.8) * (1 - Math.exp(-(i - preDelay) / (rate * 0.016)));
        const white = Math.random() * 2 - 1;
        // Gentle high-frequency damping so the reverb tail feels warm, never metallic
        lp = lp * 0.56 + white * 0.44;
        data[i] = lp * env * 0.62;
      }
    }
    return buf;
  }

  private applyNormalizationParams() {
    if (!this.compressor || !this.makeupGain || !this.ctx) return;
    const now = this.ctx.currentTime;
    if (this.dacPassthrough || !this.normalize) {
      this.compressor.threshold.setTargetAtTime(0, now, 0.04);
      this.compressor.ratio.setTargetAtTime(1, now, 0.04);
      this.makeupGain.gain.setTargetAtTime(1, now, 0.04);
      return;
    }
    const levelCfg =
      this.normLevel === "Quiet"
        ? { offsetDb: -4.0, maxGainDb: 2.0, fallbackMakeup: 0.82 }
        : this.normLevel === "Loud"
        ? { offsetDb: 3.5, maxGainDb: 8.0, fallbackMakeup: 1.22 }
        : { offsetDb: 0.0, maxGainDb: 6.0, fallbackMakeup: 1.0 };

    if (this.trackLoudnessDb !== null && Number.isFinite(this.trackLoudnessDb)) {
      const gainDb = Math.max(-18, Math.min(levelCfg.maxGainDb, -this.trackLoudnessDb + levelCfg.offsetDb));
      const linearGain = Math.pow(10, gainDb / 20);
      // Gentle true-peak safety limiter only when track gain is boosted
      this.compressor.threshold.setTargetAtTime(-2.5, now, 0.04);
      this.compressor.ratio.setTargetAtTime(3.0, now, 0.04);
      this.makeupGain.gain.setTargetAtTime(linearGain, now, 0.05);
    } else {
      const thresh = this.normLevel === "Quiet" ? -20 : this.normLevel === "Loud" ? -11 : -15;
      this.compressor.threshold.setTargetAtTime(thresh, now, 0.04);
      this.compressor.ratio.setTargetAtTime(3.0, now, 0.04);
      this.makeupGain.gain.setTargetAtTime(levelCfg.fallbackMakeup, now, 0.04);
    }
  }

  private applySpatialParams() {
    if (!this.spatialDry || !this.spatialCross || !this.spatialRoom || !this.ctx) return;
    const now = this.ctx.currentTime;
    if (this.dacPassthrough) {
      this.spatialDry.gain.setTargetAtTime(1.0, now, 0.04);
      this.spatialCross.gain.setTargetAtTime(0.0, now, 0.04);
      this.spatialRoom.gain.setTargetAtTime(0.0, now, 0.04);
      return;
    }
    const widthDelta = Math.max(-0.5, Math.min(0.8, this.stereoWidth - 1.0));
    const remixReverb = Math.max(0, Math.min(1, this.reverbLevel));
    if (this.spatialMode === "Off") {
      this.spatialDry.gain.setTargetAtTime(1.0 - remixReverb * 0.22, now, 0.04);
      this.spatialCross.gain.setTargetAtTime(-widthDelta * 0.28, now, 0.04);
      this.spatialRoom.gain.setTargetAtTime(remixReverb * 0.85, now, 0.05);
    } else if (this.spatialMode === "Crossfeed") {
      this.spatialDry.gain.setTargetAtTime(0.95 - remixReverb * 0.2, now, 0.04);
      this.spatialCross.gain.setTargetAtTime(0.24 - widthDelta * 0.16, now, 0.04);
      this.spatialRoom.gain.setTargetAtTime(remixReverb * 0.85, now, 0.05);
    } else if (this.spatialMode === "Wide") {
      this.spatialDry.gain.setTargetAtTime(0.94 - remixReverb * 0.2, now, 0.04);
      this.spatialCross.gain.setTargetAtTime(-0.14 - widthDelta * 0.22, now, 0.04);
      this.spatialRoom.gain.setTargetAtTime(Math.max(0.1 + Math.max(0, widthDelta) * 0.12, remixReverb * 0.85), now, 0.05);
    } else if (this.spatialMode === "StudioSpace") {
      this.spatialDry.gain.setTargetAtTime(0.9 - remixReverb * 0.18, now, 0.04);
      this.spatialCross.gain.setTargetAtTime(0.12 - widthDelta * 0.14, now, 0.04);
      this.spatialRoom.gain.setTargetAtTime(Math.max(0.22 + Math.max(0, widthDelta) * 0.1, remixReverb * 0.85), now, 0.05);
    } else if (this.spatialMode === "ConcertHall") {
      this.spatialDry.gain.setTargetAtTime(0.84 - remixReverb * 0.16, now, 0.04);
      this.spatialCross.gain.setTargetAtTime(0.16 - widthDelta * 0.16, now, 0.04);
      this.spatialRoom.gain.setTargetAtTime(Math.max(0.36 + Math.max(0, widthDelta) * 0.12, remixReverb * 0.9), now, 0.05);
    } else {
      // BinauralStage (and legacy DolbyStage config alias): binaural crossfeed + studio reflections
      this.spatialDry.gain.setTargetAtTime(0.88 - remixReverb * 0.18, now, 0.04);
      this.spatialCross.gain.setTargetAtTime(0.22 - widthDelta * 0.18, now, 0.04);
      this.spatialRoom.gain.setTargetAtTime(Math.max(0.26 + Math.max(0, widthDelta) * 0.12, remixReverb * 0.88), now, 0.05);
    }
  }

  /** Synchronously halts any active audio element in 0ms before resolving the next track. */
  stopImmediate() {
    this.clearBuffering();
    this.loadGen++;
    this.clearFade();
    this.switching = true;
    this.primaryAudio.pause();
    this.primaryAudio.removeAttribute("src");
    this.primaryAudio.load();
    this.directAudio.pause();
    this.directAudio.removeAttribute("src");
    this.directAudio.load();
    this.usingDirect = false;
    if (this.gainNode && this.ctx) {
      this.gainNode.gain.cancelScheduledValues(this.ctx.currentTime);
      this.gainNode.gain.setValueAtTime(0, this.ctx.currentTime);
    }
    this.switching = false;
  }

  private effectiveGain(): number {
    if (this.muted) return 0;
    return this.gainFromLinear(this.volumeValue) * Math.max(0, Math.min(1, this.fadeMultiplier));
  }

  private applyEffectiveOutputGain(immediate = false) {
    const g = this.effectiveGain();
    const silent = g <= 0;
    this.primaryAudio.muted = silent;
    this.directAudio.muted = silent;
    if (this.gainNode && this.ctx && !this.usingDirect) {
      const now = this.ctx.currentTime;
      this.gainNode.gain.cancelScheduledValues(now);
      if (immediate) {
        this.gainNode.gain.setValueAtTime(g, now);
      } else if (silent) {
        this.gainNode.gain.setTargetAtTime(0, now, 0.005);
        this.gainNode.gain.setValueAtTime(0, now + 0.025);
      } else {
        this.gainNode.gain.setTargetAtTime(g, now, 0.014);
      }
      this.primaryAudio.volume = 1;
    } else {
      this.primaryAudio.volume = this.sourceConnected ? 1 : g;
      this.directAudio.volume = g;
    }
  }

  async loadAndPlay(url: string, speed = 1.0) {
    this.clearBuffering();
    const gen = ++this.loadGen;
    this.clearFade();
    this.fadeMultiplier = 1.0;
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

    if (gen !== this.loadGen) return;

    this.primaryAudio.src = url;
    this.primaryAudio.playbackRate = speed;

    if (this.sourceConnected && this.gainNode && this.ctx && this.crossfadeMs >= 500) {
      const rampSec = Math.min(12, this.crossfadeMs / 1000);
      const now = this.ctx.currentTime;
      const g = this.effectiveGain();
      this.primaryAudio.muted = g <= 0;
      this.directAudio.muted = g <= 0;
      this.gainNode.gain.cancelScheduledValues(now);
      this.gainNode.gain.setValueAtTime(g <= 0 ? 0 : 0.02 * g, now);
      if (g > 0) {
        this.gainNode.gain.linearRampToValueAtTime(g, now + rampSec * 0.65);
      }
      this.primaryAudio.volume = 1;
    } else {
      this.applyEffectiveOutputGain(true);
    }

    this.switching = false;
    this.retryingDirect = true;
    try {
      await this.primaryAudio.play();
      this.retryingDirect = false;
    } catch (err) {
      if (gen !== this.loadGen || (err as { name?: string })?.name === "AbortError") {
        this.retryingDirect = false;
        throw err;
      }
      // Automatic direct HTMLAudio fallback (bypasses crossOrigin CORS taint if primary fails)
      this.switching = true;
      this.primaryAudio.pause();
      this.primaryAudio.removeAttribute("src");
      this.usingDirect = true;
      this.directAudio.src = url;
      this.directAudio.playbackRate = this.speedValue;
      this.applyEffectiveOutputGain(true);
      this.switching = false;
      this.retryingDirect = false;
      if (gen !== this.loadGen) return;
      await this.directAudio.play();
    }
  }

  async play() {
    this.clearFade();
    this.fadeMultiplier = 1.0;
    this.applyEffectiveOutputGain(true);
    if (!this.usingDirect && this.ctx?.state === "suspended") {
      await this.ctx.resume();
    }
    await this.activeAudio.play();
  }

  /** Reliably restarts the current track from 0:00 on Repeat One without dropping stream state. */
  async restartCurrent() {
    this.clearFade();
    this.fadeMultiplier = 1.0;
    const el = this.activeAudio;
    if (!el.getAttribute("src")) return;
    if (!this.usingDirect && this.ctx?.state === "suspended") {
      await this.ctx.resume().catch(() => {});
    }
    this.applyEffectiveOutputGain(true);
    el.currentTime = 0;
    if (el.readyState < 2) {
      el.load();
    }
    await el.play();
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
    const rawMs = (this.activeAudio.currentTime || 0) * 1000;
    if (this.usingDirect || !this.ctx) return rawMs;
    const outLatency =
      (this.ctx as AudioContext & { outputLatency?: number }).outputLatency ??
      this.ctx.baseLatency ??
      0;
    return Math.max(0, rawMs - outLatency * 1000);
  }

  getSampleRateHz(): number | null {
    return this.ctx?.sampleRate ?? null;
  }

  setTrackLoudnessDb(db: number | null) {
    this.trackLoudnessDb = typeof db === "number" && Number.isFinite(db) ? db : null;
    this.applyNormalizationParams();
  }

  setSpatialMode(mode: SpatialMode) {
    this.spatialMode = mode;
    this.applySpatialParams();
  }

  setBassBoost(db: number) {
    this.bassBoostDb = Math.max(0, Math.min(12, db));
    this.applyEqToFilters();
  }

  setStereoWidth(width: number) {
    this.stereoWidth = Math.max(0.5, Math.min(1.8, width));
    this.applySpatialParams();
  }

  setReverbLevel(level: number) {
    this.reverbLevel = Math.max(0, Math.min(1, level));
    this.applySpatialParams();
  }

  setPitchLinked(linked: boolean) {
    this.pitchLinked = linked;
    for (const el of [this.primaryAudio, this.directAudio] as Array<
      HTMLAudioElement & { preservesPitch?: boolean; webkitPreservesPitch?: boolean; mozPreservesPitch?: boolean }
    >) {
      if ("preservesPitch" in el) el.preservesPitch = !linked;
      if ("webkitPreservesPitch" in el) el.webkitPreservesPitch = !linked;
      if ("mozPreservesPitch" in el) el.mozPreservesPitch = !linked;
    }
  }

  setEightDSpeed(speed: "Off" | "Slow" | "Medium" | "Fast") {
    this.eightDSpeed = speed;
    this.updateOrbitLoop();
  }

  setSpace3DSpeed(speed: "Off" | "Slow" | "Medium" | "Fast") {
    this.space3DSpeed = speed;
    this.updateOrbitLoop();
  }

  private updateOrbitLoop() {
    if (this.orbitTimer !== null) {
      window.clearInterval(this.orbitTimer);
      this.orbitTimer = null;
    }
    const is3D = this.space3DSpeed !== "Off";
    const activeSpeed = is3D ? this.space3DSpeed : this.eightDSpeed;
    if (this.dacPassthrough || activeSpeed === "Off" || !this.orbitPanner || !this.ctx) {
      if (this.orbitPanner && this.ctx) {
        this.orbitPanner.pan.setTargetAtTime(0, this.ctx.currentTime, 0.08);
      }
      return;
    }
    // Exact mobile period timings from AppSettings.kt (EightD / Space3DSpeed)
    const periodSec = is3D
      ? activeSpeed === "Slow" ? 14 : activeSpeed === "Fast" ? 5 : 9
      : activeSpeed === "Slow" ? 16 : activeSpeed === "Fast" ? 6 : 10;
    const stepMs = 40;
    this.orbitTimer = window.setInterval(() => {
      if (!this.orbitPanner || !this.ctx) return;
      this.orbitPhase += (2 * Math.PI * (stepMs / 1000)) / periodSec;
      const pan = Math.sin(this.orbitPhase) * (is3D ? 0.92 : 0.88);
      this.orbitPanner.pan.setTargetAtTime(pan, this.ctx.currentTime, 0.035);
      if (is3D && this.spatialRoom) {
        // Gentle elevation/front-back depth cue by breathing room wetness as the sound orbits behind
        const depth = (1 - Math.cos(this.orbitPhase)) * 0.5;
        const base = Math.max(0.08, this.reverbLevel * 0.85);
        this.spatialRoom.gain.setTargetAtTime(Math.min(0.95, base + depth * 0.24), this.ctx.currentTime, 0.05);
      }
    }, stepMs);
  }

  setDacPassthrough(bypass: boolean) {
    this.dacPassthrough = bypass;
    this.applyEqToFilters();
    this.applyNormalizationParams();
    this.applySpatialParams();
    this.updateOrbitLoop();
  }

  async setOutputDevice(deviceId: string | null) {
    const sink = deviceId ?? "";
    const ctxWithSink = this.ctx as (AudioContext & { setSinkId?: (id: string) => Promise<void> }) | null;
    if (ctxWithSink && typeof ctxWithSink.setSinkId === "function") {
      await ctxWithSink.setSinkId(sink).catch(() => {});
    }
    for (const el of [this.primaryAudio, this.directAudio]) {
      const sinkEl = el as HTMLAudioElement & { setSinkId?: (id: string) => Promise<void> };
      if (typeof sinkEl.setSinkId === "function") {
        await sinkEl.setSinkId(sink).catch(() => {});
      }
    }
    this.applyEffectiveOutputGain(true);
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
    this.applyEffectiveOutputGain(false);
  }

  setMuted(muted: boolean) {
    this.muted = muted;
    this.applyEffectiveOutputGain(muted);
  }

  setSpeed(rate: number) {
    this.speedValue = Math.max(0.5, Math.min(2.0, rate));
    this.setPitchLinked(this.pitchLinked);
    this.primaryAudio.playbackRate = this.speedValue;
    this.directAudio.playbackRate = this.speedValue;
  }

  setCrossfadeMs(ms: number) {
    this.crossfadeMs = Math.max(0, Math.min(12_000, ms));
  }

  private applyEqToFilters() {
    if (!this.ctx) return;
    this.filters.forEach((f, idx) => {
      const bassAdd = idx === 0 ? this.bassBoostDb : idx === 1 ? this.bassBoostDb * 0.72 : idx === 2 ? this.bassBoostDb * 0.32 : 0;
      const base = this.eqEnabled ? this.eqBands[idx] ?? 0 : 0;
      const targetGain = !this.dacPassthrough ? Math.max(-12, Math.min(14, base + bassAdd)) : 0;
      f.gain.setTargetAtTime(targetGain, this.ctx!.currentTime, 0.03);
    });
  }

  setEqualizer(bands: number[]) {
    this.eqBands = bands.slice(0, 10);
    this.applyEqToFilters();
  }

  setEqEnabled(enabled: boolean) {
    this.eqEnabled = enabled;
    this.applyEqToFilters();
  }

  setNormalization(enabled: boolean, level: NormalizationLevel = "Normal") {
    this.normalize = enabled;
    this.normLevel = level;
    this.applyNormalizationParams();
  }

  fadeOutAndPause(durationMs = 1800) {
    this.clearFade();
    const steps = 18;
    let step = 0;
    this.fadeMultiplier = 1.0;
    this.fadeTimer = window.setInterval(() => {
      step++;
      this.fadeMultiplier = Math.max(0, 1 - step / steps);
      this.applyEffectiveOutputGain(false);
      if (step >= steps) {
        this.clearFade();
        this.pause();
        this.fadeMultiplier = 1.0;
        this.applyEffectiveOutputGain(true);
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
    if (this.orbitTimer !== null) {
      window.clearInterval(this.orbitTimer);
      this.orbitTimer = null;
    }
    this.clearBuffering();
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

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (v: number) => Math.max(12, Math.min(242, Math.round(v))).toString(16).padStart(2, "0");
  return `#${clamp(r)}${clamp(g)}${clamp(b)}`;
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return [h * 60, s, l];
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  const hn = ((h % 360) + 360) % 360;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((hn / 60) % 2) - 1));
  const m = l - c / 2;
  let r1 = 0,
    g1 = 0,
    b1 = 0;
  if (hn < 60) [r1, g1, b1] = [c, x, 0];
  else if (hn < 120) [r1, g1, b1] = [x, c, 0];
  else if (hn < 180) [r1, g1, b1] = [0, c, x];
  else if (hn < 240) [r1, g1, b1] = [0, x, c];
  else if (hn < 300) [r1, g1, b1] = [x, 0, c];
  else [r1, g1, b1] = [c, 0, x];
  return [
    Math.round((r1 + m) * 255),
    Math.round((g1 + m) * 255),
    Math.round((b1 + m) * 255),
  ];
}

function boostVibrantStop(h: number, s: number, l: number, minSat = 0.62): string {
  const sat = s < 0.08 ? 0.45 : Math.max(minSat, Math.min(0.95, s * 1.18));
  const lum = Math.max(0.42, Math.min(0.66, l < 0.35 ? l + 0.16 : l > 0.72 ? l - 0.14 : l));
  const [r, g, b] = hslToRgb(h, sat, lum);
  return rgbToHex(r, g, b);
}

/** Extracts 3 distinct vibrant hex stops from artwork to drive WebGL2 Aurora waves & fluid glow. */
export function extractArtworkPalette(url: string): Promise<string[] | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      try {
        const canvas = document.createElement("canvas");
        canvas.width = 16;
        canvas.height = 16;
        const ctx = canvas.getContext("2d");
        if (!ctx) return resolve(null);
        ctx.drawImage(img, 0, 0, 16, 16);
        const data = ctx.getImageData(0, 0, 16, 16).data;

        // Quantize pixels into 12 hue buckets weighted toward saturated, balanced-luminance pixels
        const bins = Array.from({ length: 12 }, () => ({
          weight: 0,
          hSum: 0,
          sSum: 0,
          lSum: 0,
        }));
        for (let i = 0; i < data.length; i += 4) {
          const [h, s, l] = rgbToHsl(data[i], data[i + 1], data[i + 2]);
          if (l < 0.08 || l > 0.93) continue;
          // Suppress muddy low-saturation dark browns / greys heavily
          const vibrancy = Math.pow(s, 1.55) * (0.35 + 0.65 * Math.sin(Math.PI * l));
          const w = 0.04 + vibrancy * 6.0;
          const idx = Math.floor((((h % 360) + 360) % 360) / 30) % 12;
          bins[idx].weight += w;
          bins[idx].hSum += h * w;
          bins[idx].sSum += s * w;
          bins[idx].lSum += l * w;
        }

        const populated = bins
          .filter((b) => b.weight > 0)
          .map((b) => ({
            weight: b.weight,
            h: b.hSum / b.weight,
            s: b.sSum / b.weight,
            l: b.lSum / b.weight,
          }))
          .sort((a, b) => b.weight - a.weight);

        if (populated.length === 0) {
          return resolve(["#6366f1", "#0ea5e9", "#8b5cf6"]);
        }

        const chosen = [populated[0]];
        for (const cand of populated) {
          if (chosen.length >= 3) break;
          const distinct = chosen.every((c) => {
            const dh = Math.abs(c.h - cand.h);
            const hueDist = Math.min(dh, 360 - dh);
            return hueDist >= 42;
          });
          if (distinct) chosen.push(cand);
        }

        const p = chosen[0];
        const s2 = chosen[1] ?? {
          h: (p.h + 44) % 360,
          s: Math.max(0.58, p.s),
          l: Math.min(0.64, p.l + 0.05),
        };
        const s3 = chosen[2] ?? {
          h: (p.h + 312) % 360,
          s: Math.max(0.62, p.s * 0.95),
          l: Math.max(0.42, p.l - 0.06),
        };

        resolve([
          boostVibrantStop(p.h, p.s, p.l, 0.64),
          boostVibrantStop(s2.h, s2.s, s2.l, 0.58),
          boostVibrantStop(s3.h, s3.s, s3.l, 0.6),
        ]);
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
}
