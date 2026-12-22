import React, { useState } from "react";
import { Check, ChevronRight, Plus, QrCode } from "lucide-react";
import { api } from "../api";
import { SonoraMark } from "../SonoraMark";
import type { AppConfig } from "../types";
import { PhoneQrCard } from "./PhoneQrCard";
import { GlideSelect } from "./GlideSelect";
import { deviceRegion, regionOptions } from "../regions";

const GENRES = [
  "Pop",
  "Hip-Hop",
  "R&B",
  "Indie",
  "Electronic",
  "Rock",
  "Lo-Fi",
  "Punjabi",
  "Hindi",
  "Jazz",
  "Classical",
  "K-Pop",
  "Ambient",
  "Acoustic",
];

const CURATED_ARTISTS = [
  "The Weeknd",
  "Daft Punk",
  "Tame Impala",
  "Kendrick Lamar",
  "Frank Ocean",
  "Fred again..",
  "Billie Eilish",
  "Arctic Monkeys",
  "Arijit Singh",
  "AP Dhillon",
  "Diljit Dosanjh",
  "Anuv Jain",
  "Nujabes",
  "Radiohead",
  "Hans Zimmer",
  "Taylor Swift",
];

export const OnboardingView: React.FC<{
  config: AppConfig;
  ytmSignedIn: boolean;
  spotifyConnected: boolean;
  onComplete: (patch: Partial<AppConfig>) => Promise<void> | void;
}> = ({ config, ytmSignedIn, spotifyConnected, onComplete }) => {
  const [step, setStep] = useState<1 | 2>(1);
  const [countryCode, setCountryCode] = useState(config.country_code || deviceRegion() || "US");
  const [genres, setGenres] = useState<string[]>(config.taste_genres ?? []);
  const [artists, setArtists] = useState<string[]>(config.taste_artists ?? []);
  const [artistInput, setArtistInput] = useState("");
  const [showQr, setShowQr] = useState(false);

  const toggleItem = (list: string[], setList: (v: string[]) => void, item: string) => {
    setList(list.includes(item) ? list.filter((x) => x !== item) : [...list, item]);
  };

  const addCustomArtist = (e: React.FormEvent) => {
    e.preventDefault();
    const clean = artistInput.trim();
    if (!clean) return;
    if (!artists.includes(clean)) {
      setArtists([...artists, clean]);
    }
    setArtistInput("");
  };

  const finish = () => {
    onComplete({
      onboarding_done: true,
      country_code: countryCode,
      taste_genres: genres,
      taste_artists: artists,
    });
  };

  return (
    <div className="onboarding-backdrop">
      <div className="onboarding-card">
        <div className="onboarding-head">
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <SonoraMark size={30} />
            <div>
              <h1 className="onboarding-title">Welcome to Sonora</h1>
              <div className="settings-desc">
                {step === 1
                  ? "Step 1 of 2: Region and music tastes"
                  : "Step 2 of 2: Pick favorite artists & connect services"}
              </div>
            </div>
          </div>
          <button
            type="button"
            className="pill-btn"
            onClick={() => onComplete({ onboarding_done: true })}
          >
            Skip
          </button>
        </div>

        {step === 1 ? (
          <div className="onboarding-body">
            <div className="onboarding-section">
              <div className="settings-title">Music catalog region</div>
              <div className="settings-desc" style={{ marginBottom: 10 }}>
                Controls charts and home discovery shelves cleanly without regional noise
              </div>
              <GlideSelect ariaLabel="Music catalog region" value={countryCode} options={[...regionOptions,{value:"ZZ",label:"Global"}]} onChange={setCountryCode}/>
            </div>

            <div className="onboarding-section">
              <div className="settings-title">Music genres you enjoy</div>
              <div className="settings-desc" style={{ marginBottom: 10 }}>
                Seeds your home shelves and initial listening recommendations
              </div>
              <div className="chip-row" style={{ marginBottom: 0 }}>
                {GENRES.map((g) => (
                  <button
                    key={g}
                    type="button"
                    className={`chip${genres.includes(g) ? " active" : ""}`}
                    onClick={() => toggleItem(genres, setGenres, g)}
                  >
                    {genres.includes(g) && <Check size={12} style={{ marginRight: 4 }} />}
                    {g}
                  </button>
                ))}
              </div>
            </div>
          </div>
        ) : (
          <div className="onboarding-body">
            <div className="onboarding-section">
              <div className="settings-title">Artists you listen to</div>
              <div className="settings-desc" style={{ marginBottom: 10 }}>
                Select a few artists to personalize your Home picks right away
              </div>
              <div className="chip-row" style={{ marginBottom: 10 }}>
                {[...new Set([...CURATED_ARTISTS, ...artists])].map((a) => (
                  <button
                    key={a}
                    type="button"
                    className={`chip${artists.includes(a) ? " active" : ""}`}
                    onClick={() => toggleItem(artists, setArtists, a)}
                  >
                    {artists.includes(a) && <Check size={12} style={{ marginRight: 4 }} />}
                    {a}
                  </button>
                ))}
              </div>
              <form onSubmit={addCustomArtist} style={{ display: "flex", gap: 8 }}>
                <input
                  className="field-input"
                  style={{ flex: 1 }}
                  placeholder="Add any artist name..."
                  value={artistInput}
                  onChange={(e) => setArtistInput(e.target.value)}
                />
                <button type="submit" className="pill-btn">
                  <Plus size={14} />
                  <span>Add</span>
                </button>
              </form>
            </div>

            <div className="onboarding-section">
              <div className="settings-title">Optional account sync</div>
              <div className="settings-desc" style={{ marginBottom: 10 }}>
                {ytmSignedIn ? "YouTube Music connected" : "Link your account from Sonora on your phone"}
              </div>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <button
                  type="button"
                  className={`pill-btn${spotifyConnected ? " primary" : ""}`}
                  onClick={() => api.openSpotifyLogin()}
                >
                  {spotifyConnected ? "Spotify connected" : "Connect Spotify"}
                </button>
                <button
                  type="button"
                  className={`pill-btn${showQr ? " primary" : ""}`}
                  onClick={() => setShowQr((q) => !q)}
                >
                  <QrCode size={14} />
                  <span>{showQr ? "Hide Phone QR" : "Pair from phone"}</span>
                </button>
              </div>
              {showQr && (
                <div style={{ marginTop: 12 }}>
                  <PhoneQrCard />
                </div>
              )}
            </div>
          </div>
        )}

        <div className="onboarding-foot">
          {step === 2 ? (
            <button type="button" className="pill-btn" onClick={() => setStep(1)}>
              Back
            </button>
          ) : (
            <div />
          )}
          {step === 1 ? (
            <button type="button" className="pill-btn primary" onClick={() => setStep(2)}>
              <span>Next</span>
              <ChevronRight size={15} />
            </button>
          ) : (
            <button type="button" className="pill-btn primary" onClick={finish}>
              <Check size={15} />
              <span>Start listening</span>
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
