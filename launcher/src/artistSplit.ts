export interface ArtistSegment {
  name: string;
  separatorAfter: string;
}

/**
 * Mirrors sonora-model's split_artist_segments so every artist attribution
 * under a song title can be clicked individually without losing separators.
 */
export function splitArtistSegments(artist: string): ArtistSegment[] {
  if (!artist || !artist.trim()) return [];
  const result: ArtistSegment[] = [];
  let cursor = 0;
  let i = 0;

  while (i < artist.length) {
    let sepLen: number | null = null;
    if (artist[i] === "," && i + 1 < artist.length && /\s/.test(artist[i + 1])) {
      let end = i + 1;
      while (end < artist.length && /\s/.test(artist[end])) end++;
      sepLen = end - i;
    } else if (
      i + 2 < artist.length &&
      /\s/.test(artist[i]) &&
      artist[i + 1] === "&" &&
      /\s/.test(artist[i + 2])
    ) {
      let start = i;
      while (start > cursor && /\s/.test(artist[start - 1])) start--;
      let end = i + 2;
      while (end < artist.length && /\s/.test(artist[end])) end++;
      i = start;
      sepLen = end - i;
    }

    if (sepLen !== null) {
      const part = artist.slice(cursor, i).trim();
      const sep = artist.slice(i, i + sepLen);
      if (part.length > 0) {
        result.push({ name: part, separatorAfter: sep });
      }
      cursor = i + sepLen;
      i = cursor;
    } else {
      i++;
    }
  }

  const tail = artist.slice(cursor).trim();
  if (tail.length > 0) {
    result.push({ name: tail, separatorAfter: "" });
  } else if (result.length > 0) {
    result[result.length - 1].separatorAfter = "";
  }
  return result;
}
