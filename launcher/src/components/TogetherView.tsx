import React, {useEffect, useRef, useState} from "react";
import { Copy, Link2, LogOut, Mic, Play, QrCode, Send, Square, UsersRound, UserPlus } from "lucide-react";
import type { Track } from "../types";
import type { RoomSession, RoomTrack, RoomView } from "../together/session";
import { CoverArt } from "./CoverArt";
import { recordVoice, type VoiceClip } from "../together/voice";
import { inviteQr } from "../together/inviteQr";
import { RubberSegment } from "./RubberSegment";
import { SquishSwitch } from "./SquishSwitch";

export function toRoomTrack(track: Track | null | undefined): RoomTrack | null {
  if (!track || !/^[A-Za-z0-9_-]{11}$/.test(track.id)) return null;
  return { id: track.id, title: track.title, artist: track.artist, thumb: track.thumbnail_url, length: track.duration_text, album: track.album_name };
}

export function fromRoomTrack(track: RoomTrack): Track {
  const parts = track.length?.split(":").map(Number) ?? [];
  const duration = parts.length && parts.every(Number.isFinite) ? parts.reduce((total, part) => total * 60 + part, 0) * 1000 : null;
  return { id: track.id, title: track.title, artist: track.artist, thumbnail_url: track.thumb, duration_text: track.length, duration_ms: duration, album_name: track.album, is_explicit: false };
}

type Props = {
  compact?: boolean;
  profileName?: string;
  room: RoomView | null;
  starting: boolean;
  session: RoomSession | null;
  picksPlayNow: boolean;
  onPicksPlayNow: (value: boolean) => void;
  onStart: (name: string, code: string | null, askToJoin: boolean) => Promise<void>;
  onLeave: () => void;
};

export const TogetherView: React.FC<Props> = ({compact=false, profileName, room, starting, session, picksPlayNow, onPicksPlayNow, onStart, onLeave}) => {
  const [name, setName] = useState("");
  const [code, setCode] = useState("");
  const [ask, setAsk] = useState(true);
  const [entryMode, setEntryMode] = useState<"host"|"join">("host");
  const [message, setMessage] = useState("");
  const [copied, setCopied] = useState(false);
  const [linkCopied, setLinkCopied] = useState(false);
  const [showInvite, setShowInvite] = useState(false);
  const [recording, setRecording] = useState<"talk" | "note" | "starting" | null>(null);
  const [voiceError, setVoiceError] = useState("");
  const stopRecording = useRef<(() => Promise<void>) | null>(null);
  const generation = useRef(0);
  const chatHistory = useRef<HTMLDivElement>(null);
  const followChat = useRef(true);
  useEffect(() => {
    if (followChat.current && chatHistory.current) chatHistory.current.scrollTop = chatHistory.current.scrollHeight;
  }, [room?.chat.length]);
  useEffect(() => {
    setRecording(null);
    return () => {
      generation.current++;
      void stopRecording.current?.().catch(()=>{});
      stopRecording.current = null;
    };
  }, [session]);
  const toggleVoice = async (live: boolean) => {
    if (recording === "starting") return;
    if (stopRecording.current) {
      const stop = stopRecording.current;
      stopRecording.current = null;
      await stop().catch((error)=>setVoiceError(String(error)));
      setRecording(null);
      return;
    }
    if (!session) return;
    setVoiceError("");
    setRecording("starting");
    const attempt = ++generation.current;
    try {
      const stop = await recordVoice(live, (packet)=>session.sendVoice(packet), (error)=>setVoiceError(error), () => {
        if (generation.current === attempt) { stopRecording.current = null; setRecording(null); }
      });
      if (generation.current !== attempt) { await stop(); return; }
      stopRecording.current = stop;
      setRecording(live ? "talk" : "note");
    } catch (error) {
      if (generation.current === attempt) { setVoiceError(String(error)); setRecording(null); }
    }
  };
  return <div className={`together-page${compact?" is-panel":""}`}>
    {!compact&&<header className="page-header"><h1 className="hero-title">Listen together</h1></header>}
    {!room ? <div className="together-start">
      <div className="together-intro"><div className="together-intro-icon"><UsersRound size={33} strokeWidth={1.5}/></div><h2>Music is better together</h2><p>Start a room or join friends to listen in sync.</p></div>
      <RubberSegment<"host"|"join"> size="md" aria-label="Room mode" value={entryMode} onChange={setEntryMode} items={[{value:"host",label:"Host"},{value:"join",label:"Join"}]}/>
      <form className="together-card together-entry-card" onSubmit={event=>{event.preventDefault();void onStart(name||profileName||"Listener",entryMode==="host"?null:code,ask);}}>
        <label>Your name<input className="field-input" value={name} placeholder={profileName || "Listener"} maxLength={40} onChange={e=>setName(e.target.value)}/></label>
        {entryMode==="host"?<div className="together-option"><span>Approve join requests</span><SquishSwitch checked={ask} onChange={setAsk} ariaLabel="Approve join requests"/></div>:<label>Room code<input className="field-input" value={code} onChange={e=>setCode(e.target.value)} placeholder="Code or invite link" aria-label="Room code"/></label>}
        <button type="submit" className="pill-btn primary" disabled={starting||(entryMode==="join"&&!code.trim())}>{entryMode==="host"?<Play size={15}/>:<UserPlus size={15}/>} {starting?"Connecting":entryMode==="host"?"Start room":"Join room"}</button>
      </form>
    </div> : <div className="together-grid">
      <div className="together-stack">
        <section className="together-card"><div className="together-card-head"><div><span className="detail-kind">{room.phase === "live" ? "Connected" : room.phase}</span><h2>{room.hosting ? "Your room" : room.hostName || "Listening room"}</h2></div><button className="pill-btn" onClick={()=>{ generation.current++; void stopRecording.current?.().catch(()=>{}); stopRecording.current=null; setRecording(null); onLeave(); }}><LogOut size={15}/>{room.hosting ? "End room" : "Leave"}</button></div>
          <button className="together-code" onClick={()=>navigator.clipboard.writeText(room.code.match(/.{4}/g)?.join("-") || room.code).then(()=>{setCopied(true); window.setTimeout(()=>setCopied(false),1500);}).catch(()=>{})}>{room.code.match(/.{4}/g)?.join("-")}<Copy size={16}/><span>{copied ? "Copied" : "Copy code"}</span></button>
          <button type="button" className="pill-btn" onClick={()=>navigator.clipboard.writeText(`https://sonora.kuberbassi.com/together/#code=${room.code}`).then(()=>{setLinkCopied(true);window.setTimeout(()=>setLinkCopied(false),1500);}).catch(()=>{})}><Link2 size={14}/>{linkCopied?"Link copied":"Copy invite link"}</button>
          <button type="button" className="pill-btn" aria-expanded={showInvite} onClick={()=>setShowInvite(value=>!value)}><QrCode size={14}/>{showInvite?"Hide QR":"Invite QR"}</button>
          {showInvite && <div className="together-invite"><RoomInviteQr code={room.code}/><div><strong>Scan to join</strong><p>Open your phone camera and scan this invite.</p></div></div>}
          <p>{room.relays} connected relays {room.endedReason ? " · " + room.endedReason : ""}</p>
          {room.track && <div className="together-track"><CoverArt src={room.track.thumb} title={room.track.title}/><div><strong>{room.track.title}</strong><p>{room.track.artist}</p></div></div>}
          {room.hosting && <div className="together-option"><span>Let members control playback</span><SquishSwitch checked={room.open} onChange={value=>session?.setOpen(value)} ariaLabel="Let members control playback"/></div>}
          {room.hosting ? <div className="together-option"><span>Ask before letting people in</span><SquishSwitch checked={room.askToJoin} onChange={value=>session?.setAskToJoin(value)} ariaLabel="Ask before letting people in"/></div> : <div className="together-option"><span>Picking a song plays it now</span><SquishSwitch checked={picksPlayNow} onChange={onPicksPlayNow} ariaLabel="Picking a song plays it now"/></div>}
          {room.holding && <p>Paused locally. The room keeps playing.</p>}
        </section>
        <section className="together-card"><h2>Members ({room.members.length})</h2>{room.members.map((m)=><div className="together-member" key={m.id}><span>{m.name}{m.host ? " · Host" : m.id === room.myId ? " · You" : ""}</span>{room.hosting && m.id !== room.myId && <button className="pill-btn" onClick={()=>void session?.remove(m.id)}>Remove</button>}</div>)}
          {room.hosting && room.requests.length > 0 && <><h3>Join requests</h3>{room.requests.map((m)=><div className="together-member" key={m.id}><span>{m.name}</span><button className="pill-btn primary" onClick={()=>session?.approve(m.id)}>Approve</button><button className="pill-btn" onClick={()=>session?.reject(m.id)}>Decline</button></div>)}</>}
        </section>
      </div>
      <section className="together-card together-chat"><h2>Room chat</h2><div className="together-chat-history" role="log" ref={chatHistory} onScroll={event=>{const el=event.currentTarget;followChat.current=el.scrollHeight-el.scrollTop-el.clientHeight<60;}}>{room.chat.length === 0 && <p>No messages yet.</p>}{room.chat.map((line,i)=><div key={line.at + ":" + i} className={line.system ? "together-system" : line.mine ? "together-message mine" : "together-message"}>{!line.system && <strong>{line.name}</strong>}<p>{line.text}</p>{line.voice && <VoiceNote clip={line.voice}/>}</div>)}</div><form className="together-chat-form" onSubmit={(e)=>{e.preventDefault(); session?.say(message); setMessage("");}}><input aria-label="Room message" className="field-input" value={message} onChange={(e)=>setMessage(e.target.value)} placeholder="Message" maxLength={300}/><button className="pill-btn primary" disabled={!message.trim() || room.phase !== "live"} aria-label="Send message"><Send size={15}/></button></form>
        <div className="together-voice-actions"><button type="button" className={`pill-btn${recording === "talk" ? " primary" : ""}`} disabled={room.phase !== "live" || recording === "starting" || recording === "note"} onClick={()=>void toggleVoice(true)}>{recording === "talk" ? <Square size={14}/> : <Mic size={14}/>} {recording === "talk" ? "Stop talking" : "Talk live"}</button>
        <button type="button" className={`pill-btn${recording === "note" ? " primary" : ""}`} disabled={room.phase !== "live" || recording === "starting" || recording === "talk"} onClick={()=>void toggleVoice(false)}>{recording === "note" ? <Square size={14}/> : <Mic size={14}/>} {recording === "note" ? "Send voice note" : "Voice note"}</button></div>
        {voiceError && <p className="comment-error" role="alert">{voiceError}</p>}
      </section>
    </div>}
  </div>;
};

function RoomInviteQr({code}: {code:string}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const matrix = inviteQr(`https://sonora.kuberbassi.com/together/#code=${code}`);
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (!element || !context) return;
    const scale = 6;
    element.width = element.height = (matrix.length + 8) * scale;
    context.fillStyle = "#fff"; context.fillRect(0,0,element.width,element.height);
    context.fillStyle = "#111";
    matrix.forEach((row,y) => row.forEach((dark,x) => {if(dark) context.fillRect((x+4)*scale,(y+4)*scale,scale,scale);}));
  },[code]);
  return <canvas className="together-invite-qr" ref={canvas} role="img" aria-label="Room invite QR code"/>;
}

function VoiceNote({clip}: {clip: VoiceClip}) {
  const [url,setUrl] = useState("");
  useEffect(() => {
    const objectUrl = URL.createObjectURL(clip.audio);
    setUrl(objectUrl);
    return () => URL.revokeObjectURL(objectUrl);
  },[clip.audio]);
  return <audio className="together-voice-note" src={url || undefined} controls preload="metadata" aria-label={`Voice note, ${Math.ceil(clip.ms/1000)} seconds`}/>;
}
