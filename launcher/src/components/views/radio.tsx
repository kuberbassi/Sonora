import React, { useEffect, useState } from "react";
import { Radio as RadioIcon, Search } from "lucide-react";
import { EmptyState } from "../PageChrome";
import type { RadioStation } from "../../types";
import { TransportPlayGlyph, WaveformBars } from "../TransportGlyphs";

function RadioArtwork({src}: {src?:string|null}) {
  const [failed,setFailed] = useState(false);
  useEffect(()=>setFailed(false),[src]);
  return src && !failed ? <img className="station-art" src={src} alt="" loading="lazy" onError={()=>setFailed(true)}/> : <div className="station-art placeholder"><RadioIcon size={22}/></div>;
}

export const RadioView: React.FC<{
  stations: RadioStation[];
  loading: boolean;
  activeStationUrl: string | null;
  countryCode?: string;
  onSearch: (q: string) => void;
  onPlayStation: (s: RadioStation) => void;
}> = ({ stations, loading, activeStationUrl, countryCode, onSearch, onPlayStation }) => {
  const [query, setQuery] = useState("");

  return (
    <div className="view-enter">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          onSearch(query);
        }}
        className="inline-form"
      >
        <input
          className="field-input"
          placeholder="Search stations, genres, or cities"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button type="submit" className="pill-btn primary" disabled={loading}>
          <Search size={14} />
          <span>{loading ? "Loading" : "Find stations"}</span>
        </button>
      </form>

      <div className="station-mood-hub">
        <span className="inspector-section-kicker">Mood mixes</span>
        <div className="station-mood-chips">
          {[
            "Energy",
            "Feel Good",
            "Romantic",
            "Focus",
            "Sleep",
            "Sad Songs",
            "Party",
            "Chill",
            "Workout",
          ].map((mood) => (
            <button
              key={mood}
              type="button"
              className={`remix-preset-chip${query.toLowerCase() === mood.toLowerCase() ? " is-active" : ""}`}
              disabled={loading}
              onClick={() => {
                setQuery(mood);
                onSearch(mood);
              }}
            >
              {mood}
            </button>
          ))}
        </div>
      </div>

      <div className="station-filters">
        {[{label:"Your region",value:""},{label:"Worldwide",value:"worldwide"}, ...(countryCode === "IN" ? ["Delhi", "Red FM", "Radio City", "Radio Mirchi", "Big FM"].map(name=>({label:name,value:name})) : ["Pop", "Jazz", "News"].map(name=>({label:name,value:name})))].map(filter => <button key={filter.label} type="button" className={`pill-btn${query === filter.value ? " primary" : ""}`} disabled={loading} onClick={()=>{setQuery(filter.value);onSearch(filter.value);}}>{filter.label}</button>)}
      </div>
      {!stations.length ? <EmptyState icon={<RadioIcon size={26}/>} title={loading ? "Finding radio stations" : "No stations found"} description={loading ? "Loading available broadcasts." : "Try a station name, genre or country."}/> : <div className="station-grid">
        {stations.map((s) => {
          const active = activeStationUrl === s.stream_url;
          return (
            <button
              key={s.id}
              type="button"
              className={`station-card${active ? " active" : ""}`}
              onClick={() => onPlayStation(s)}
            >
              <div className="station-art-wrap">
                <RadioArtwork src={s.favicon}/>
              </div>
              <div className="station-meta">
                <div className="shelf-title">{s.name}</div>
                <div className="shelf-sub">
                  {[s.country, s.bitrate ? `${s.bitrate} kbps` : null].filter(Boolean).join(" · ")}
                </div>
              </div>
              <span className="station-play-badge">
                {active ? <WaveformBars playing size="sm" /> : <TransportPlayGlyph size={14} />}
              </span>
            </button>
          );
        })}
      </div>}
    </div>
  );
};
