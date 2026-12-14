import React, { useEffect, useState } from "react";
import { Activity, CheckCircle2, Cpu, Info, Layers, Radio, RefreshCw, Speaker, X } from "lucide-react";
import { api } from "../api";
import type { SignalPathSnapshot, StreamPlaybackInfo } from "../types";

function formatCodec(codec: string | { Unknown: string } | undefined): string {
  if (!codec) return "Unknown";
  if (typeof codec === "string") return codec.toUpperCase();
  return codec.Unknown || "Unknown";
}

function formatKhz(hz: number | undefined): string {
  if (!hz || hz <= 0) return "--";
  return hz % 1000 === 0 ? `${hz / 1000} kHz` : `${(hz / 1000).toFixed(1)} kHz`;
}

export const SignalPathModal: React.FC<{
  open: boolean;
  onClose: () => void;
  nativeActive: boolean;
  webaudioRateHz: number | null;
  streamInfo: StreamPlaybackInfo | null;
  softwareVolume01: number;
  durationSec: number;
}> = ({
  open,
  onClose,
  nativeActive,
  webaudioRateHz,
  streamInfo,
  softwareVolume01,
  durationSec,
}) => {
  const [snapshot, setSnapshot] = useState<SignalPathSnapshot | null>(null);
  const [loading, setLoading] = useState(false);

  const refresh = async () => {
    setLoading(true);
    try {
      const snap = await api.audioGetSignalPath({
        webaudioActive: !nativeActive,
        webaudioRateHz,
        sourceLabel: streamInfo?.source_label ?? null,
        mimeType: streamInfo?.mime_type ?? null,
        bitrateKbps: streamInfo?.bitrate_kbps ?? null,
        lossless: streamInfo?.lossless ?? null,
        durationSec: durationSec > 0 ? durationSec : null,
        softwareVolume: softwareVolume01,
      });
      setSnapshot(snap);
    } catch {
      // Ignore if running outside Tauri webview
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    refresh();
    const id = window.setInterval(refresh, 1500);
    return () => window.clearInterval(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, nativeActive, streamInfo?.stream_url, webaudioRateHz, softwareVolume01]);

  if (!open) return null;

  const bitPerfectOk = snapshot?.bit_perfect === "VerifiedBitExact";
  const bitPerfectText = bitPerfectOk
    ? "Verified Bit-Exact Hardware Output (no DSP, no resampling, no mixer)"
    : snapshot && typeof snapshot.bit_perfect === "object" && "NotBitPerfect" in snapshot.bit_perfect
      ? snapshot.bit_perfect.NotBitPerfect.reason
      : "Probing pipeline...";

  const resampleText =
    snapshot?.dsp.resampling === "None"
      ? "None (native rate preserved)"
      : snapshot?.dsp.resampling &&
          typeof snapshot.dsp.resampling === "object" &&
          "Active" in snapshot.dsp.resampling
        ? `${snapshot.dsp.resampling.Active.resampler}: ${formatKhz(snapshot.dsp.resampling.Active.from_hz)} -> ${formatKhz(snapshot.dsp.resampling.Active.to_hz)}`
        : "None";

  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 1200,
        background: "rgba(0,0,0,0.62)",
        backdropFilter: "blur(18px)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 24,
      }}
      onClick={onClose}
    >
      <div
        className="glass-surface"
        style={{
          width: "min(560px, 100%)",
          maxHeight: "88vh",
          overflowY: "auto",
          borderRadius: 20,
          border: "1px solid rgba(255,255,255,0.14)",
          background: "rgba(18, 18, 22, 0.9)",
          padding: 22,
          color: "var(--text-primary, #f5f5f7)",
          boxShadow: "0 24px 72px rgba(0,0,0,0.55)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 14 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <Activity size={18} />
            <div>
              <div style={{ fontSize: 16, fontWeight: 700 }}>Signal Path</div>
              <div style={{ fontSize: 12, opacity: 0.7 }}>
                End-to-end runtime verification ({snapshot?.immersion || "Probing"})
              </div>
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button type="button" className="icon-btn" onClick={refresh} aria-label="Refresh signal path">
              <RefreshCw size={15} className={loading ? "spin" : ""} />
            </button>
            <button type="button" className="icon-btn" onClick={onClose} aria-label="Close signal path">
              <X size={16} />
            </button>
          </div>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 10,
            padding: "10px 14px",
            borderRadius: 12,
            marginBottom: 16,
            background: bitPerfectOk ? "rgba(52, 199, 89, 0.14)" : "rgba(255, 255, 255, 0.06)",
            border: bitPerfectOk ? "1px solid rgba(52, 199, 89, 0.45)" : "1px solid rgba(255,255,255,0.1)",
          }}
        >
          {bitPerfectOk ? <CheckCircle2 size={16} color="#4ade80" /> : <Info size={16} />}
          <span style={{ fontSize: 13, fontWeight: 500 }}>{bitPerfectText}</span>
        </div>

        {snapshot && (
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <StageRow
              icon={<Radio size={15} />}
              stage="1. Source"
              headline={
                snapshot.source
                  ? [
                      formatCodec(snapshot.source.codec),
                      snapshot.source.bit_depth
                        ? `${snapshot.source.bit_depth}-bit`
                        : snapshot.source.bitrate_kbps
                          ? `${snapshot.source.bitrate_kbps} kbps`
                          : null,
                      formatKhz(snapshot.source.sample_rate_hz),
                      snapshot.source.channel_layout,
                    ]
                      .filter(Boolean)
                      .join(" · ")
                  : "Awaiting stream"
              }
              subline={`Provider: ${snapshot.source_provider} · Container: ${snapshot.source?.container || "--"}${snapshot.source?.lossless ? " · Lossless" : ""}`}
            />

            <StageRow
              icon={<Cpu size={15} />}
              stage="2. Decoder & Internal PCM"
              headline={snapshot.decoder_name}
              subline={
                snapshot.decoded_pcm
                  ? `Float32 · ${formatKhz(snapshot.decoded_pcm.sample_rate_hz)} · ${snapshot.decoded_pcm.channel_layout}`
                  : "Pending buffer"
              }
            />

            <StageRow
              icon={<Layers size={15} />}
              stage="3. DSP, Resampler & Policy"
              headline={
                snapshot.dsp.reference_bypass
                  ? "Reference Bypass (zero optional DSP)"
                  : `Sonora Studio (${snapshot.dsp.active_effects.join(", ") || "Neutral"})`
              }
              subline={[
                `Resampling: ${resampleText}`,
                `Software Volume: ${snapshot.dsp.software_volume_db.toFixed(1)} dB`,
                snapshot.dsp.downmix ? `Layout: ${snapshot.dsp.downmix}` : null,
              ]
                .filter(Boolean)
                .join(" · ")}
            />

            <StageRow
              icon={<Speaker size={15} />}
              stage="4. Output Hardware"
              headline={
                snapshot.output
                  ? `${snapshot.output.device_name} · ${snapshot.output.share_mode}`
                  : "No hardware output active"
              }
              subline={
                snapshot.output
                  ? `${snapshot.output.is_float ? "Float32" : `${snapshot.output.bit_depth}-bit PCM`} · ${formatKhz(snapshot.output.sample_rate_hz)} · ${snapshot.output.channel_layout} · Underruns: ${snapshot.health.underruns}${snapshot.output.platform_spatial_active ? " · Windows Spatial Active" : ""}`
                  : undefined
              }
            />
          </div>
        )}
      </div>
    </div>
  );
};

const StageRow: React.FC<{
  icon: React.ReactNode;
  stage: string;
  headline: string;
  subline?: string;
}> = ({ icon, stage, headline, subline }) => (
  <div
    style={{
      padding: "11px 14px",
      borderRadius: 12,
      background: "rgba(255,255,255,0.04)",
      border: "1px solid rgba(255,255,255,0.08)",
      display: "flex",
      alignItems: "flex-start",
      gap: 12,
    }}
  >
    <div style={{ marginTop: 2, opacity: 0.8 }}>{icon}</div>
    <div style={{ flex: 1, minWidth: 0 }}>
      <div style={{ fontSize: 11, textTransform: "uppercase", letterSpacing: 0.6, opacity: 0.6, marginBottom: 2 }}>
        {stage}
      </div>
      <div style={{ fontSize: 14, fontWeight: 600 }}>{headline}</div>
      {subline && <div style={{ fontSize: 12, opacity: 0.72, marginTop: 2 }}>{subline}</div>}
    </div>
  </div>
);
