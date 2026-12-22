// Same slow D-major chord progression and bell scale as Android's CalmSynth.
const CHORDS = [
  [50, 57, 62, 66, 69, 76],
  [47, 54, 61, 62, 66, 69],
  [43, 50, 57, 59, 62, 66],
  [45, 52, 57, 61, 64, 71],
];
const SCALE = [74, 76, 78, 81, 83];

export class WrappedMusic {
  private readonly context = new AudioContext();
  private readonly volume = this.context.createGain();
  private readonly pad = this.context.createBiquadFilter();
  private readonly wave = this.context.createPeriodicWave(new Float32Array(4), new Float32Array([0, 1, .18, .05]));
  private interval: number | undefined;
  private suspendTimer: number | undefined;
  private nextChord = 0;
  private nextBell = 0;
  private chord = 0;
  private audible = false;
  private closed = false;

  constructor() {
    this.volume.gain.value = 0;
    this.volume.connect(this.context.destination);
    this.pad.type = "lowpass";
    this.pad.frequency.value = 1450;
    this.pad.connect(this.volume);
    // A soft, short room echo behind the chord pad.
    const echo = this.context.createDelay(0.5);
    const feedback = this.context.createGain();
    const wet = this.context.createGain();
    echo.delayTime.value = .17;
    feedback.gain.value = .32;
    wet.gain.value = .22;
    this.pad.connect(echo);
    echo.connect(feedback).connect(echo);
    echo.connect(wet).connect(this.volume);
  }

  private note(midi: number, at: number, duration: number, attack: number, release: number, level: number, pan: number, detune = 0) {
    const oscillator = this.context.createOscillator();
    oscillator.setPeriodicWave(this.wave);
    oscillator.frequency.value = 440 * 2 ** ((midi - 69) / 12);
    oscillator.detune.value = detune;
    const envelope = this.context.createGain();
    const stereo = this.context.createStereoPanner();
    stereo.pan.value = pan;
    envelope.gain.setValueAtTime(0, at);
    envelope.gain.linearRampToValueAtTime(level, at + attack);
    envelope.gain.setValueAtTime(level, at + duration - release);
    envelope.gain.linearRampToValueAtTime(0, at + duration);
    oscillator.connect(envelope).connect(stereo).connect(this.pad);
    oscillator.onended = () => { oscillator.disconnect(); envelope.disconnect(); stereo.disconnect(); };
    oscillator.start(at);
    oscillator.stop(at + duration + .01);
  }

  private schedule() {
    const now = this.context.currentTime;
    while (this.nextChord < now + 1) {
      const at = Math.max(now + .02, this.nextChord);
      const notes = CHORDS[this.chord % CHORDS.length];
      const attack = this.chord === 0 ? 3 : 4;
      for (const midi of notes) {
        this.note(midi, at, 13, attack, 4, .026, -.45, 4);
        this.note(midi, at, 13, attack, 4, .026, .45, -4);
      }
      this.note(notes[0] - 12, at, 13, attack, 4, .045, 0);
      this.chord++;
      this.nextChord = at + 9;
    }
    while (this.nextBell < now + 1) {
      const at = Math.max(now + .02, this.nextBell);
      const midi = SCALE[Math.floor(Math.random() * SCALE.length)] + (Math.random() < .5 ? 0 : 12);
      this.note(midi, at, 4.5, .02, 4.4, .027, Math.random() * 1.2 - .6);
      this.nextBell = at + 1.8 + Math.random() * 2.8;
    }
  }

  setAudible(audible: boolean) {
    if (this.closed || this.audible === audible) return;
    this.audible = audible;
    window.clearTimeout(this.suspendTimer);
    if (audible) {
      void this.context.resume().then(() => {
        if (this.closed || !this.audible) return;
        const now = this.context.currentTime;
        if (!this.nextChord) { this.nextChord = now + .05; this.nextBell = now + 2.5; }
        this.volume.gain.cancelScheduledValues(now);
        this.volume.gain.setTargetAtTime(.7, now, .55);
        this.schedule();
        window.clearInterval(this.interval);
        this.interval = window.setInterval(() => this.schedule(), 250);
      }).catch(() => {});
    } else {
      window.clearInterval(this.interval);
      this.volume.gain.cancelScheduledValues(this.context.currentTime);
      this.volume.gain.setTargetAtTime(0, this.context.currentTime, .12);
      this.suspendTimer = window.setTimeout(() => { if (!this.audible && !this.closed) void this.context.suspend().catch(() => {}); }, 700);
    }
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    window.clearInterval(this.interval);
    window.clearTimeout(this.suspendTimer);
    this.volume.gain.cancelScheduledValues(this.context.currentTime);
    this.volume.gain.setTargetAtTime(0, this.context.currentTime, .12);
    window.setTimeout(() => { void this.context.close().catch(() => {}); }, 750);
  }
}
