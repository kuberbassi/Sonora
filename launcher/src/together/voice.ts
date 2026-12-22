import { fromBase64, toBase64 } from "./crypto";

export interface VoiceMessage {
  t: "voice";
  id: string;
  seq: number;
  data: string;
  cfg?: string;
  ms: number;
  last: boolean;
  live: boolean;
}

export interface VoiceClip {
  id: string;
  audio: Blob;
  ms: number;
}

export function packFrames(frames: Uint8Array[]): string {
  const bytes = new Uint8Array(frames.reduce((sum, frame) => sum + frame.length + 2, 0));
  let offset = 0;
  for (const frame of frames) {
    if (frame.length > 65535) throw new Error("Voice frame is too large");
    bytes[offset++] = frame.length >>> 8;
    bytes[offset++] = frame.length & 255;
    bytes.set(frame, offset);
    offset += frame.length;
  }
  return toBase64(bytes);
}

export function unpackFrames(data: string): Uint8Array[] {
  const bytes = fromBase64(data);
  if (bytes.length > 65536) throw new Error("Voice packet is too large");
  const frames: Uint8Array[] = [];
  for (let offset = 0; offset < bytes.length;) {
    if (offset + 2 > bytes.length) throw new Error("Invalid voice packet");
    const length = bytes[offset] * 256 + bytes[offset + 1];
    offset += 2;
    if (!length || offset + length > bytes.length) throw new Error("Invalid voice frame");
    frames.push(bytes.slice(offset, offset + length));
    offset += length;
  }
  return frames;
}

/** Convert the raw AAC-LC frames used by Android to an ADTS audio stream. */
export function voiceAudio(config: Uint8Array, frames: Uint8Array[]): Blob {
  if (config.length < 2) throw new Error("Missing voice codec setup");
  const profile = ((config[0] >>> 3) & 31) - 1;
  const frequency = ((config[0] & 7) << 1) | (config[1] >>> 7);
  const channels = (config[1] >>> 3) & 15;
  if (profile !== 1 || frequency > 12 || channels !== 1) throw new Error("Unsupported room voice codec");
  return new Blob(frames.map((frame) => {
    const length = frame.length + 7;
    if (length > 8191) throw new Error("Invalid AAC frame");
    const output = new Uint8Array(length);
    output.set([0xff, 0xf1, (profile << 6) | (frequency << 2) | (channels >>> 2),
      ((channels & 3) << 6) | (length >>> 11), (length >>> 3) & 255, ((length & 7) << 5) | 31, 0xfc]);
    output.set(frame, 7);
    return output;
  }), { type: "audio/aac" });
}

const SAMPLE_RATE = 16000;
const FRAME_SAMPLES = 1024;
const PACKET_FRAMES = 16;
const MAX_SECONDS = 60;

export async function recordVoice(live: boolean, send: (message: VoiceMessage) => void, onError: (error: string) => void, onStopped: () => void): Promise<() => Promise<void>> {
  if (typeof AudioEncoder === "undefined" || !navigator.mediaDevices?.getUserMedia) {
    throw new Error("Recording AAC voice requires an available microphone and supported WebView");
  }
  const config: AudioEncoderConfig = { codec: "mp4a.40.2", sampleRate: SAMPLE_RATE, numberOfChannels: 1, bitrate: 24000 };
  const support = await AudioEncoder.isConfigSupported(config);
  if (!support.supported) throw new Error("AAC voice recording is unavailable on this computer");
  const stream = await navigator.mediaDevices.getUserMedia({audio: {channelCount: 1, echoCancellation: true, noiseSuppression: true}, video:false});
  let context: AudioContext | null = null;
  let encoder: AudioEncoder | null = null;
  let timer: number | undefined;
  let stopping = false;
  let sequence = 0;
  let frames: Uint8Array[] = [];
  let totalFrames = 0;
  let samples = 0;
  let setup = new Uint8Array([0x14, 0x08]); // AAC-LC, 16 kHz, mono.
  const id = crypto.randomUUID();

  const publish = (last: boolean) => {
    if (frames.length === 0 && !last) return;
    send({t:"voice",id,seq:sequence,data:packFrames(frames), cfg:sequence===0 ? toBase64(setup) : undefined, ms: Math.round(totalFrames*FRAME_SAMPLES*1000/SAMPLE_RATE),last,live});
    sequence++;
    frames = [];
  };
  const cleanup = () => {
    if (timer !== undefined) window.clearTimeout(timer);
    stream.getTracks().forEach((track)=>track.stop());
    if (encoder && encoder.state !== "closed") encoder.close();
    if (context && context.state !== "closed") void context.close();
  };
  try {
    context = new AudioContext({sampleRate:SAMPLE_RATE});
    if (context.sampleRate !== SAMPLE_RATE) throw new Error("Microphone cannot use the room sample rate");
    const source = context.createMediaStreamSource(stream);
    const processor = context.createScriptProcessor(2048,1,1);
    const silent = context.createGain();
    silent.gain.value = 0;
    encoder = new AudioEncoder({
      output: (chunk, metadata) => {
        const description = metadata?.decoderConfig?.description;
        if (description && sequence === 0) {
          const bytes = ArrayBuffer.isView(description) ? new Uint8Array(description.buffer, description.byteOffset, description.byteLength) : new Uint8Array(description);
          setup = new Uint8Array(bytes);
        }
        const bytes = new Uint8Array(chunk.byteLength);
        chunk.copyTo(bytes);
        frames.push(bytes);
        totalFrames++;
        if (frames.length >= PACKET_FRAMES) publish(false);
      },
      error: (error) => { stopping = true; cleanup(); onError(error.message); onStopped(); },
    });
    encoder.configure(config);
    processor.onaudioprocess = (event) => {
      if (stopping || !encoder || encoder.state !== "configured") return;
      const data = event.inputBuffer.getChannelData(0);
      const audio = new AudioData({format:"f32-planar",sampleRate:SAMPLE_RATE,numberOfFrames:data.length,numberOfChannels:1,timestamp:Math.round(samples*1000000/SAMPLE_RATE),data});
      samples += data.length;
      encoder.encode(audio);
      audio.close();
    };
    source.connect(processor);
    processor.connect(silent);
    silent.connect(context.destination);
    await context.resume();
    const stop = async () => {
      if (stopping) return;
      stopping = true;
      processor.disconnect();
      source.disconnect();
      try {
        if (encoder?.state === "configured") await encoder.flush();
        if (sequence || frames.length) publish(true);
      } finally { cleanup(); onStopped(); }
    };
    timer = window.setTimeout(()=>void stop().catch((error)=>onError(String(error))),MAX_SECONDS*1000);
    return stop;
  } catch (error) {
    cleanup();
    throw error;
  }
}
