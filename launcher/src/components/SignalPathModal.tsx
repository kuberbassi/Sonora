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
      // Ignore outside Tauri runtime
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
    ? "Bit-Exact Hardware Output (Exclusive mode, zero DSP)"
    : snapshot && typeof snapshot.bit_perfect === "object" && "NotBitPerfect" in snapshot.bit_perfect
      ? snapshot.bit_perfect.NotBitPerfect.reason
      : "Verifying audio pipeline...";

  const resampleText =
    snapshot?.dsp.resampling === "None"
      ? "Native rate preserved"
      : snapshot?.dsp.resampling &&
          typeof snapshot.dsp.resampling === "object" &&
          "Active" in snapshot.dsp.resampling
        ? `${snapshot.dsp.resampling.Active.resampler} (${formatKhz(snapshot.dsp.resampling.Active.from_hz)} to ${formatKhz(snapshot.dsp.resampling.Active.to_hz)})`
        : "Native rate preserved";

  return (
    <div className="signal-modal-backdrop" onClick={onClose}>
      <div
        className="signal-modal-card"
        role="dialog"
        aria-modal="true"
        aria-label="Audio Signal Path"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="signal-modal-head">
          <div className="signal-modal-title-group">
            <span className="signal-modal-badge-icon">
              <Activity size={16} />
            </span>
            <div>
              <div className="signal-modal-title">Audio signal path</div>
              <div className="signal-modal-sub">
                Live pipeline verification
                {snapshot?.immersion ? ` · ${snapshot.immersion.replace(/([a-z])([A-Z])/g, "$1 $2")}` : ""}
              </div>
            </div>
          </div>
          <div className="signal-modal-actions">
            <button
              type="button"
              className="icon-btn"
              onClick={refresh}
              aria-label="Refresh signal path"
            >
              <RefreshCw size={14} className={loading ? "spin" : ""} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={onClose}
              aria-label="Close signal path"
            >
              <X size={16} />
            </button>
          </div>
        </div>

        <div className={`signal-verdict-banner${bitPerfectOk ? " is-exact" : ""}`}>
          {bitPerfectOk ? <CheckCircle2 size={15} /> : <Info size={15} />}
          <span>{bitPerfectText}</span>
        </div>

        {snapshot && (
          <div className="signal-stage-list">
            <StageRow
              icon={<Radio size={15} />}
              step="01"
              stage="Source"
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
              subline={(() => {
                const rawTokens = [
                  ...(snapshot.source_provider || "").split("·"),
                  snapshot.source?.container || "Stream",
                  snapshot.source?.lossless ? "Lossless" : "",
                ];
                const seen = new Set<string>();
                const deduped: string[] = [];
                for (const raw of rawTokens) {
                  const token = raw.trim();
                  if (!token) continue;
                  const key = token.toLowerCase();
                  if (seen.has(key)) continue;
                  seen.add(key);
                  deduped.push(token);
                }
                return deduped.join(" · ");
              })()}
            />

            <StageRow
              icon={<Cpu size={15} />}
              step="02"
              stage="Decoder"
              headline={snapshot.decoder_name}
              subline={
                snapshot.decoded_pcm
                  ? `32-bit Float PCM · ${formatKhz(snapshot.decoded_pcm.sample_rate_hz)} · ${snapshot.decoded_pcm.channel_layout}`
                  : "Ready"
              }
            />

            <StageRow
              icon={<Layers size={15} />}
              step="03"
              stage="Processing"
              headline={
                snapshot.dsp.reference_bypass
                  ? "Direct Reference Bypass"
                  : snapshot.dsp.active_effects.length > 0
                    ? snapshot.dsp.active_effects.join(", ")
                    : "Neutral Studio Output"
              }
              subline={[
                resampleText,
                `Gain ${snapshot.dsp.software_volume_db.toFixed(1)} dB`,
                snapshot.dsp.downmix ? snapshot.dsp.downmix : null,
              ]
                .filter(Boolean)
                .join(" · ")}
            />

            <StageRow
              icon={<Speaker size={15} />}
              step="04"
              stage="Output"
              headline={
                snapshot.output
                  ? `${snapshot.output.device_name} · ${snapshot.output.share_mode}`
                  : "System audio output"
              }
              subline={
                snapshot.output
                  ? `${snapshot.output.is_float ? "32-bit Float" : `${snapshot.output.bit_depth}-bit PCM`} · ${formatKhz(snapshot.output.sample_rate_hz)} · ${snapshot.output.channel_layout}${snapshot.output.platform_spatial_active && !snapshot.dsp.reference_bypass && snapshot.immersion !== "OrdinaryStereo" ? " · Spatial Audio" : ""}`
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
  step: string;
  stage: string;
  headline: string;
  subline?: string;
}> = ({ icon, step, stage, headline, subline }) => (
  <div className="signal-stage-card">
    <div className="signal-stage-icon">{icon}</div>
    <div className="signal-stage-body">
      <div className="signal-stage-kicker">
        <span>{step}</span>
        <span>{stage}</span>
      </div>
      <div className="signal-stage-headline">{headline}</div>
      {subline && <div className="signal-stage-subline">{subline}</div>}
    </div>
  </div>
);
