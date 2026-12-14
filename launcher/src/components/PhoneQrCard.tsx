import React, { useCallback, useEffect, useMemo, useState } from "react";
import { RefreshCw, Smartphone } from "lucide-react";
import { api } from "../api";
import type { PhonePairingOffer } from "../types";
import { encodeQrMatrix } from "../utils/qrSvg";

export const PhoneQrCard: React.FC<{
  onCancel?: () => void;
}> = ({ onCancel }) => {
  const [offer, setOffer] = useState<PhonePairingOffer | null>(null);
  const [secondsLeft, setSecondsLeft] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const startOffer = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const next = await api.startPhonePairing();
      setOffer(next);
      setSecondsLeft(next.expires_in_sec);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    startOffer();
    return () => {
      api.cancelPhonePairing().catch(() => {});
      onCancel?.();
    };
  }, [startOffer]);

  useEffect(() => {
    if (secondsLeft <= 0) return;
    const t = window.setInterval(() => {
      setSecondsLeft((s) => (s > 0 ? s - 1 : 0));
    }, 1000);
    return () => window.clearInterval(t);
  }, [secondsLeft > 0]);

  const matrix = useMemo(() => {
    if (!offer) return null;
    try {
      return encodeQrMatrix(offer.link);
    } catch {
      return null;
    }
  }, [offer]);

  return (
    <div className="qr-pair-card">
      <div className="qr-pair-head">
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Smartphone size={15} />
          <span className="settings-title">Sign in from Sonora Mobile</span>
        </div>
        <button
          type="button"
          className="icon-btn"
          title="Refresh pairing code"
          onClick={startOffer}
        >
          <RefreshCw size={14} className={loading ? "spin" : ""} />
        </button>
      </div>

      {error ? (
        <div className="qr-pair-error">
          <p>{error}</p>
          <button type="button" className="pill-btn" onClick={startOffer}>
            Try again
          </button>
        </div>
      ) : loading || !matrix || !offer ? (
        <div className="qr-skeleton">Preparing encrypted LAN pairing code</div>
      ) : (
        <div className="qr-pair-body">
          <div className="qr-svg-frame">
            <svg
              viewBox={`0 0 ${matrix.length + 8} ${matrix.length + 8}`}
              className="qr-svg"
              role="img"
              aria-label="Phone pairing QR code"
            >
              <rect
                x={0}
                y={0}
                width={matrix.length + 8}
                height={matrix.length + 8}
                fill="#ffffff"
              />
              {matrix.map((row, y) =>
                row.map((dark, x) =>
                  dark ? (
                    <rect
                      key={`${x}-${y}`}
                      x={x + 4}
                      y={y + 4}
                      width={1}
                      height={1}
                      fill="#0b0b0d"
                    />
                  ) : null
                )
              )}
            </svg>
          </div>
          <div className="qr-pair-meta">
            <p className="settings-desc">
              Open Sonora on your phone -&gt; Settings -&gt; Link a device -&gt; Computer and scan this code on the same Wi-Fi. Transfers YouTube Music, Spotify, Last.fm, and Discord together.
            </p>
            <div className="qr-pair-status">
              <span className="quality-pill">
                {secondsLeft > 0 ? `Expires in ${secondsLeft}s` : "Code expired"}
              </span>
              {secondsLeft === 0 && (
                <button type="button" className="pill-btn" onClick={startOffer}>
                  Generate new code
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
