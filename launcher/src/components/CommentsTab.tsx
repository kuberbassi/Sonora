import React, { useEffect, useRef, useState } from "react";
import { ChevronDown, MessageSquare, RefreshCw, Send, ThumbsUp, Trash2 } from "lucide-react";
import { api } from "../api";
import { EmptyState } from "./PageChrome";
import type { CommentPage, SongComment } from "../types";

const unique = (comments: SongComment[]) => Array.from(new Map(comments.map((comment) => [comment.id, comment])).values());

export const CommentsTab: React.FC<{ videoId: string | null }> = ({ videoId }) => {
  const [page, setPage] = useState<CommentPage | null>(null);
  const [source, setSource] = useState<string | null>(null);
  const [off, setOff] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [draft, setDraft] = useState("");
  const [posting, setPosting] = useState(false);
  const [refresh, setRefresh] = useState(0);
  const epoch = useRef(0);
  const valid = Boolean(videoId && /^[A-Za-z0-9_-]{11}$/.test(videoId));
  useEffect(() => {
    const current = ++epoch.current;
    setPage(null); setError(""); setOff(false); setSource(null); setDraft(""); setLoading(false); setPosting(false);
    if (!valid || !videoId) return;
    setLoading(true);
    api.openCommentThread(videoId).then(async (thread) => {
      if (current !== epoch.current) return;
      setSource(thread.from_video ? "Music video comments" : "YouTube comments");
      setOff(thread.turned_off || !thread.first_token);
      if (!thread.first_token) return;
      const result = await api.fetchCommentPage(thread.first_token);
      if (current === epoch.current) setPage(result);
    }).catch((e) => { if (current === epoch.current) setError(String(e)); }).finally(() => { if (current === epoch.current) setLoading(false); });
    return () => { epoch.current++; };
  }, [videoId, refresh, valid]);
  const loadMore = async () => {
    if (!page?.next || loading) return;
    const current = epoch.current;
    setLoading(true); setError("");
    try { const more = await api.fetchCommentPage(page.next); if (current === epoch.current) setPage((prev) => prev ? { ...prev, next: more.next, comments: unique([...prev.comments, ...more.comments]) } : more); }
    catch (e) { if (current === epoch.current) setError(String(e)); }
    finally { if (current === epoch.current) setLoading(false); }
  };
  const post = async () => {
    if (!page?.create_params || !draft.trim() || posting) return;
    const current = epoch.current;
    setPosting(true); setError("");
    try {
      const response = await api.mutateComment("post", page.create_params, draft);
      if (current !== epoch.current) return;
      setDraft("");
      if (response.comments.length) setPage((prev) => prev ? { ...prev, comments: unique([...response.comments, ...prev.comments]) } : prev);
      else setRefresh((v) => v + 1);
    } catch (e) { if (current === epoch.current) setError(String(e)); }
    finally { if (current === epoch.current) setPosting(false); }
  };
  if (!valid) return <EmptyState compact icon={<MessageSquare size={24}/>} title={videoId ? "Comments unavailable" : "Nothing playing"} description={videoId ? "This source has no YouTube comment thread." : "Play a track to join its conversation."}/>;
  return <div className="comments-panel">
    <div className="comments-heading"><div><h3>Discussion</h3><small>{source || "Loading YouTube comments"}</small></div><button type="button" className="shelf-nav-btn" aria-label="Refresh comments" onClick={() => setRefresh((r) => r + 1)} disabled={loading}><RefreshCw size={15} className={loading ? "spin" : ""} /></button></div>
    {page?.create_params && <form className="comment-composer" onSubmit={(e) => { e.preventDefault(); void post(); }}><textarea className="field-input" aria-label="Write a comment" placeholder="Write a comment" value={draft} onChange={(e) => setDraft(e.target.value)} maxLength={10000}/><button className="pill-btn primary" type="submit" disabled={!draft.trim() || posting}><Send size={14} /> Post</button></form>}
    {error && <div className="comment-error" role="alert">{error}<button type="button" className="pill-btn" onClick={() => setRefresh((r) => r + 1)}>Retry</button></div>}
    {off && <EmptyState compact icon={<MessageSquare size={24}/>} title="Comments unavailable" description="This track has no open comment thread."/>}
    {loading && !page && <p className="settings-desc">Loading comments...</p>}
    {page && !off && !page.comments.length && <p className="settings-desc">No comments yet.</p>}
    {page?.comments.map((comment) => <CommentItem key={comment.id} comment={comment} onRefresh={() => setRefresh((v) => v + 1)} onDelete={() => setPage((p) => p ? {...p, comments: p.comments.filter((c) => c.id !== comment.id)} : p)} />)}
    {page?.next && <button type="button" className="pill-btn comment-more" disabled={loading} onClick={loadMore}>{loading ? "Loading" : "More comments"}</button>}
  </div>;
};

function CommentItem({ comment, onRefresh, onDelete }: { comment: SongComment; onRefresh: () => void; onDelete: () => void }) {
  const [replies, setReplies] = useState<SongComment[]>([]);
  const [cursor, setCursor] = useState(comment.replies_token);
  const [expanded, setExpanded] = useState(false);
  const [replyOpen, setReplyOpen] = useState(false);
  const [reply, setReply] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [liked, setLiked] = useState(comment.liked);
  const loadReplies = async () => {
    setExpanded(true);
    if (!cursor || busy) return;
    setBusy(true); setError("");
    try { const result = await api.fetchCommentPage(cursor); setReplies((prev) => unique([...prev, ...result.comments])); setCursor(result.next); }
    catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  const act = async (action: string, deleting = false) => {
    if (busy || (deleting && !window.confirm("Delete this comment?"))) return;
    setBusy(true); setError("");
    try { await api.mutateComment("action", action); if (deleting) onDelete(); else setLiked((value)=>!value); }
    catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  const sendReply = async () => {
    if (!comment.reply_params || !reply.trim() || busy) return;
    setBusy(true); setError("");
    try { const result = await api.mutateComment("reply", comment.reply_params, reply); setReply(""); setReplyOpen(false); setExpanded(true); if (result.comments.length) setReplies((prev) => unique([...prev, ...result.comments])); else onRefresh(); }
    catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  const action = liked ? comment.unlike_action : comment.like_action;
  return <article className="comment-item">
    {comment.avatar_url ? <img className="comment-avatar" src={comment.avatar_url} alt="" /> : <span className="comment-avatar comment-avatar-placeholder">{comment.author[0] || "?"}</span>}
    <div className="comment-content"><div className="comment-byline"><strong>{comment.author}</strong>{comment.by_creator && <span className="comment-creator">Creator</span>}<small>{comment.published}</small></div><p>{comment.text}</p>
      <div className="comment-actions">{action ? <button type="button" disabled={busy} aria-pressed={liked} onClick={() => act(action)}><ThumbsUp size={14} />{liked ? comment.likes_with_mine || comment.likes || "Liked" : comment.likes || "Like"}</button> : <span><ThumbsUp size={14}/>{comment.likes || "0"}</span>}
      {(comment.replies_token || replies.length > 0) && <button type="button" disabled={busy} onClick={() => expanded ? setExpanded(false) : replies.length ? setExpanded(true) : void loadReplies()}><ChevronDown size={14}/>{expanded ? "Hide replies" : `${comment.replies || replies.length || "View"} replies`}</button>}
      {comment.reply_params && <button type="button" onClick={() => setReplyOpen((v) => !v)}>Reply</button>}
      {comment.mine && comment.delete_action && <button type="button" aria-label="Delete comment" disabled={busy} onClick={() => act(comment.delete_action!, true)}><Trash2 size={14}/></button>}</div>
      {replyOpen && <form className="comment-composer" onSubmit={(e) => { e.preventDefault(); void sendReply(); }}><textarea className="field-input" value={reply} aria-label="Reply" placeholder="Write a reply" maxLength={10000} onChange={(e) => setReply(e.target.value)}/><button type="submit" className="pill-btn" disabled={busy || !reply.trim()}>Reply</button></form>}
      {error && <p role="alert" className="comment-error">{error}</p>}
      {expanded && <div className="comment-replies">{replies.map((r) => <CommentItem key={r.id} comment={r} onDelete={() => setReplies((prev) => prev.filter((x) => x.id !== r.id))} onRefresh={onRefresh} />)}{cursor && <button className="pill-btn" disabled={busy} onClick={loadReplies}>{busy ? "Loading" : "More replies"}</button>}</div>}
    </div>
  </article>;
}
