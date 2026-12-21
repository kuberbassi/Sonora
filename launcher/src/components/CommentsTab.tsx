import React, { useEffect, useState } from "react";
import { MessageSquare, ThumbsUp } from "lucide-react";
import { api } from "../api";
import type { SongComment } from "../types";

export const CommentsTab: React.FC<{ videoId: string | null }> = ({ videoId }) => {
  const [comments, setComments] = useState<SongComment[]>([]);
  const [nextToken, setNextToken] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [turnedOff, setTurnedOff] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setComments([]);
    setNextToken(null);
    setTurnedOff(false);
    setError(null);
    if (!videoId || videoId.includes(":")) return;

    setLoading(true);
    api
      .openCommentThread(videoId)
      .then(async (thread) => {
        if (cancelled) return;
        if (thread.turned_off || !thread.first_token) {
          setTurnedOff(thread.turned_off);
          return;
        }
        const page = await api.fetchCommentPage(thread.first_token);
        if (cancelled) return;
        setComments(page.comments);
        setNextToken(page.next);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [videoId]);

  const loadMore = async () => {
    if (!nextToken || loading) return;
    setLoading(true);
    try {
      const page = await api.fetchCommentPage(nextToken);
      setComments((prev) => [...prev, ...page.comments]);
      setNextToken(page.next);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  if (!videoId || videoId.includes(":")) {
    return (
      <div className="inspector-empty">
        <MessageSquare size={22} />
        <p>Comments are available for YouTube Music tracks.</p>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12, padding: "8px 0" }}>
      {loading && comments.length === 0 && (
        <div className="settings-desc" style={{ padding: "8px 4px" }}>Loading comments...</div>
      )}
      {turnedOff && (
        <div className="settings-desc" style={{ padding: "8px 4px" }}>
          Comments are turned off for this track.
        </div>
      )}
      {error && (
        <div className="settings-desc" style={{ color: "#ff7b7b", padding: "8px 4px" }}>
          {error}
        </div>
      )}
      {!loading && !turnedOff && !error && comments.length === 0 && (
        <div className="settings-desc" style={{ padding: "8px 4px" }}>No comments yet.</div>
      )}
      {comments.map((c) => (
        <div
          key={c.id}
          style={{
            display: "flex",
            gap: 10,
            padding: "8px 10px",
            borderRadius: 10,
            background: "var(--surface-soft, rgba(255,255,255,0.04))",
          }}
        >
          {c.avatar_url ? (
            <img
              src={c.avatar_url}
              alt=""
              style={{ width: 28, height: 28, borderRadius: "50%", objectFit: "cover", flexShrink: 0 }}
            />
          ) : (
            <div
              style={{
                width: 28,
                height: 28,
                borderRadius: "50%",
                background: "rgba(255,255,255,0.12)",
                flexShrink: 0,
              }}
            />
          )}
          <div style={{ minWidth: 0, flex: 1 }}>
            <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
              <span style={{ fontSize: 12.5, fontWeight: 600 }}>{c.author}</span>
              {c.by_creator && <span className="quality-pill">Creator</span>}
              {c.published && (
                <span style={{ fontSize: 11.5, opacity: 0.55 }}>{c.published}</span>
              )}
            </div>
            <p style={{ fontSize: 13, lineHeight: 1.45, margin: "4px 0 6px", whiteSpace: "pre-wrap" }}>
              {c.text}
            </p>
            <div style={{ display: "flex", gap: 12, fontSize: 11.5, opacity: 0.7, alignItems: "center" }}>
              <span style={{ display: "inline-flex", gap: 4, alignItems: "center" }}>
                <ThumbsUp size={11} /> {c.likes || "0"}
              </span>
              {c.replies && <span>{c.replies} replies</span>}
            </div>
          </div>
        </div>
      ))}
      {nextToken && (
        <button type="button" className="pill-btn" disabled={loading} onClick={loadMore}>
          {loading ? "Loading..." : "Load more comments"}
        </button>
      )}
    </div>
  );
};
