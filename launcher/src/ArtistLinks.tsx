import React from "react";
import { splitArtistSegments } from "./artistSplit";

interface Props {
  artist: string;
  artistId?: string | null;
  onOpenArtist: (name: string, browseId?: string | null) => void;
}

export const ArtistLinks: React.FC<Props> = ({ artist, artistId, onOpenArtist }) => {
  const segments = splitArtistSegments(artist);
  if (segments.length === 0) return <span>{artist}</span>;
  const singleId = segments.length === 1 ? artistId : undefined;
  return (
    <>
      {segments.map((seg, idx) => (
        <React.Fragment key={`${seg.name}-${idx}`}>
          <span
            role="button"
            tabIndex={0}
            className="artist-link"
            onClick={(e) => {
              e.stopPropagation();
              onOpenArtist(seg.name, singleId);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                e.stopPropagation();
                onOpenArtist(seg.name, singleId);
              }
            }}
          >
            {seg.name}
          </span>
          {seg.separatorAfter}
        </React.Fragment>
      ))}
    </>
  );
};
