import { useEffect, useMemo, useState } from "react";
import { Pencil, Plus, Trash2 } from "lucide-react";
import { api } from "../api";
import type { GeneratedMix, SmartPlaylist, SmartRule, SmartRules, SmartSongFact, SmartSort, SmartSource } from "../types";
import { GlideSelect } from "./GlideSelect";
import { ShelfCard } from "./ShelfCard";

const DAY = 86_400_000;
const defaults: SmartRules = { from: "EVERYTHING", match: "ALL", conditions: [], sort: "MOST_PLAYED", limit: 50 };
const sources: Record<SmartSource, string> = { EVERYTHING: "Everything", HISTORY: "Played", LIKED: "Liked", DOWNLOADS: "Downloads" };
const sorts: Record<SmartSort, string> = { MOST_PLAYED: "Most played", RECENTLY_PLAYED: "Recently played", LONGEST_UNPLAYED: "Longest since played", NEWEST: "Newest to you", TITLE: "Title, A to Z", ARTIST: "Artist, A to Z", SHUFFLE: "Shuffled each day" };
const presets: Array<{ name: string; rules: SmartRules }> = [
  { name: "On repeat", rules: {...defaults, from: "HISTORY", conditions: [{type:"plays", atLeast:3, withinDays:30}]} },
  { name: "Forgotten favourites", rules: {...defaults, from: "LIKED", conditions: [{type:"not_played", days:90}], sort:"LONGEST_UNPLAYED"} },
  { name: "New to you", rules: {...defaults, from: "HISTORY", conditions: [{type:"new", days:30}], sort:"NEWEST", limit:100} },
  { name: "All-time top 100", rules: {...defaults, from: "HISTORY", limit:100} },
  { name: "Lossless on this device", rules: {...defaults, from: "DOWNLOADS", conditions: [{type:"lossless"}], sort:"ARTIST", limit:null} },
  { name: "Liked this week", rules: {...defaults, from: "LIKED", conditions: [{type:"plays", atLeast:1, withinDays:7}], sort:"RECENTLY_PLAYED"} },
];

const ruleNames: Record<SmartRule["type"], string> = {plays:"Played at least", not_played:"Not played for", new:"New to you within", liked:"Liked", downloaded:"Downloaded", lossless:"Lossless download", artist:"Artist contains"};
const options = (values: Record<string,string>) => Object.entries(values).map(([value,label]) => ({value,label}));
const fold = (text:string) => text.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
const ruleLabel = (rule:SmartRule) => rule.type === "plays" ? `Played ${rule.atLeast}+ times${rule.withinDays ? ` in ${rule.withinDays} days` : ""}` : rule.type === "not_played" || rule.type === "new" ? `${ruleNames[rule.type]} ${rule.days} days` : rule.type === "artist" ? `By ${rule.name}` : ruleNames[rule.type];
const summary = (rules:SmartRules) => [sources[rules.from], ...rules.conditions.filter(rule => rule.type !== "artist" || rule.name.trim()).map(ruleLabel)].join(rules.match === "ANY" ? " / " : " · ");

function dailyOrder(id: string, seed: string) {
  let hash = 2166136261;
  for (const ch of `${seed}:${id}`) hash = Math.imul(hash ^ ch.charCodeAt(0), 16777619);
  return hash >>> 0;
}

export function evaluateSmartPlaylist(playlist: SmartPlaylist, facts: SmartSongFact[], now = Date.now()): GeneratedMix {
  const { rules } = playlist;
  const last = (fact:SmartSongFact) => fact.played_at_ms[0] ?? 0;
  const first = (fact:SmartSongFact) => Math.min(fact.played_at_ms[fact.played_at_ms.length - 1] ?? Infinity, fact.downloaded_at_ms ?? Infinity);
  const count = (fact:SmartSongFact, days:number|null) => days === null ? fact.played_at_ms.length : fact.played_at_ms.filter(at => at >= now - days * DAY).length;
  const conditions = rules.conditions.filter(rule => rule.type !== "artist" || rule.name.trim());
  const test = (rule:SmartRule, fact:SmartSongFact) => {
    switch (rule.type) {
      case "plays": return count(fact,rule.withinDays) >= Math.max(1,rule.atLeast);
      case "not_played": return last(fact) < now - rule.days * DAY;
      case "new": return Number.isFinite(first(fact)) && first(fact) >= now - rule.days * DAY;
      case "liked": return fact.liked;
      case "downloaded": return fact.downloaded_at_ms !== null;
      case "lossless": return fact.lossless;
      case "artist": return fold(fact.track.artist).includes(fold(rule.name.trim()));
    }
  };
  const picked = facts.filter(fact => {
    const from = rules.from === "EVERYTHING" || (rules.from === "HISTORY" && fact.played_at_ms.length > 0) || (rules.from === "LIKED" && fact.liked) || (rules.from === "DOWNLOADS" && fact.downloaded_at_ms !== null);
    return from && (!conditions.length || (rules.match === "ALL" ? conditions.every(rule => test(rule,fact)) : conditions.some(rule => test(rule,fact))));
  });
  const playRule = rules.conditions.find((rule):rule is Extract<SmartRule,{type:"plays"}> => rule.type === "plays" && rule.withinDays !== null);
  const days = playRule?.withinDays ?? null;
  const playCounts = new Map(picked.map(fact => [fact.track.id,count(fact,days)]));
  const date = new Date(now);
  const seed = `${playlist.id}:${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
  const collator = new Intl.Collator(undefined,{sensitivity:"variant"});
  const sort = (a:SmartSongFact,b:SmartSongFact) => {
    switch (rules.sort) {
      case "MOST_PLAYED": return (playCounts.get(b.track.id) ?? 0) - (playCounts.get(a.track.id) ?? 0) || last(b) - last(a);
      case "RECENTLY_PLAYED": return last(b) - last(a);
      case "LONGEST_UNPLAYED": return last(a) - last(b);
      case "NEWEST": return (Number.isFinite(first(b)) ? first(b) : -Infinity) - (Number.isFinite(first(a)) ? first(a) : -Infinity);
      case "TITLE": return collator.compare(a.track.title,b.track.title);
      case "ARTIST": return collator.compare(a.track.artist,b.track.artist) || collator.compare(a.track.title,b.track.title);
      case "SHUFFLE": return dailyOrder(a.track.id,seed) - dailyOrder(b.track.id,seed);
    }
  };
  picked.sort((a,b) => sort(a,b) || a.track.id.localeCompare(b.track.id));
  return { id:`smart:${playlist.id}`, title:playlist.name, subtitle:summary(rules), tracks:(rules.limit && rules.limit > 0 ? picked.slice(0,rules.limit) : picked).map(fact => fact.track) };
}

export async function loadSmartMix(id:string) {
  const [playlists,facts] = await Promise.all([api.getSmartPlaylists(),api.getSmartSongFacts()]);
  const playlist = playlists.find(item => `smart:${item.id}` === id);
  return playlist ? evaluateSmartPlaylist(playlist,facts) : null;
}

function newRule(type:SmartRule["type"]):SmartRule {
  if (type === "plays") return {type,atLeast:1,withinDays:30};
  if (type === "not_played" || type === "new") return {type,days:30};
  if (type === "artist") return {type,name:""};
  return {type};
}

export function SmartPlaylistsPanel({ revision, onOpen, onPlay, onNotify }: {revision:string; onOpen:(mix:GeneratedMix)=>void; onPlay:(mix:GeneratedMix)=>void; onNotify:(message:string)=>void}) {
  const [playlists,setPlaylists] = useState<SmartPlaylist[]>([]);
  const [facts,setFacts] = useState<SmartSongFact[]>([]);
  const [loading,setLoading] = useState(true);
  const [draft,setDraft] = useState<SmartPlaylist|null>(null);
  const [saving,setSaving] = useState(false);
  const [error,setError] = useState("");
  useEffect(() => {
    let active = true;
    Promise.all([api.getSmartPlaylists(),api.getSmartSongFacts()]).then(([saved,known]) => {
      if (active) { setPlaylists([...saved].sort((a,b) => b.createdAt-a.createdAt)); setFacts(known); setError(""); }
    }).catch(error => {if(active) setError(String(error));}).finally(() => {if(active) setLoading(false);});
    return () => {active = false;};
  },[revision]);
  const mixes = useMemo(() => playlists.map(playlist => evaluateSmartPlaylist(playlist,facts)),[playlists,facts]);
  const preview = useMemo(() => draft ? evaluateSmartPlaylist(draft,facts) : null,[draft,facts]);
  const create = (preset?:typeof presets[number]) => setDraft({id:crypto.randomUUID(),name:preset?.name ?? "New smart playlist",rules:preset?.rules ?? defaults,createdAt:Date.now()});
  const update = (change:Partial<SmartRules>) => setDraft(old => old ? {...old,rules:{...old.rules,...change}} : old);
  const changeRule = (idx:number,rule:SmartRule) => {if(draft) update({conditions:draft.rules.conditions.map((entry,i) => i === idx ? rule : entry)});};
  const persist = async (next:SmartPlaylist[]) => {
    if (saving) return;
    setSaving(true);
    try {await api.saveSmartPlaylists(next); setPlaylists([...next].sort((a,b) => b.createdAt-a.createdAt)); setDraft(null);}
    catch (error) {onNotify(String(error));}
    finally {setSaving(false);}
  };
  return <section className="section-block smart-library">
    <div className="section-head"><h2 className="section-heading">Smart playlists</h2><button type="button" className="pill-btn primary" disabled={loading} onClick={() => create()}><Plus size={15}/> New smart playlist</button></div>
    {error && <p className="settings-desc" role="alert">{error}</p>}
    {loading ? <p className="settings-desc">Loading your library...</p> : mixes.length === 0 ? <p className="settings-desc">Create playlists that update automatically as you listen, like songs on repeat or forgotten favourites.</p> : <div className="shelf-grid">{mixes.map((mix,i) => {
      const playlist = playlists[i];
      return <ShelfCard key={mix.id} title={mix.title} subtitle={`${mix.tracks.length} songs · ${mix.subtitle}`} coverUrl={mix.tracks[0]?.thumbnail_url} collageUrls={[...new Set(mix.tracks.map(track => track.thumbnail_url).filter((url):url is string=>Boolean(url)))].slice(0,4)} onOpen={() => onOpen(mix)} onPlay={mix.tracks.length ? () => onPlay(mix) : undefined} cornerTools={<button type="button" className="shelf-corner-btn" aria-label={`Edit ${mix.title}`} onClick={(event)=>{event.stopPropagation();setDraft(playlist);}}><Pencil size={14}/></button>}/>;
    })}</div>}
    <div className="smart-presets"><h3>Start from a preset</h3><div className="smart-preset-grid">{presets.map(preset => <button type="button" key={preset.name} className="smart-preset-card" disabled={loading} onClick={() => create(preset)}><span className="smart-preset-icon"><Plus size={19}/></span><strong>{preset.name}</strong><span>Customize rules</span></button>)}</div></div>
    {draft && <div className="artwork-lightbox-backdrop" onClick={()=>{if(!saving)setDraft(null);}}><form className="playlist-edit-modal smart-editor" role="dialog" aria-modal="true" aria-label="Edit smart playlist" onClick={event=>event.stopPropagation()} onSubmit={event=>{event.preventDefault(); if(draft.name.trim()){ const saved={...draft,name:draft.name.trim()}; void persist(playlists.some(item=>item.id===draft.id)?playlists.map(item=>item.id===draft.id?saved:item):[...playlists,saved]); }}}>
      <h2>{playlists.some(item=>item.id===draft.id) ? "Edit smart playlist" : "New smart playlist"}</h2>
      <label>Name<input className="field-input" value={draft.name} onChange={event=>setDraft({...draft,name:event.target.value})} required/></label>
      <label>From<GlideSelect options={options(sources)} value={draft.rules.from} onChange={value=>update({from:value as SmartSource})}/></label>
      <label>Match<GlideSelect options={[{value:"ALL",label:"All rules"},{value:"ANY",label:"Any rule"}]} value={draft.rules.match} onChange={value=>update({match:value as SmartRules["match"]})}/></label>
      <div className="smart-rules">{draft.rules.conditions.map((rule,idx)=><div className="smart-rule" key={idx}><span>{ruleNames[rule.type]}</span>{rule.type==="plays"&&<><input type="number" className="field-input" min={1} aria-label="Minimum plays" value={rule.atLeast} onChange={event=>changeRule(idx,{...rule,atLeast:Math.max(1,Number(event.target.value))})}/><GlideSelect options={[{value:"any",label:"Any time"},...[7,30,90,180,365].map(days=>({value:String(days),label:`${days} days`}))]} value={rule.withinDays===null?"any":String(rule.withinDays)} onChange={value=>changeRule(idx,{...rule,withinDays:value==="any"?null:Number(value)})}/></>}{(rule.type==="not_played"||rule.type==="new")&&<input className="field-input" type="number" aria-label="Days" min={1} value={rule.days} onChange={event=>changeRule(idx,{...rule,days:Math.max(1,Number(event.target.value))})}/>} {rule.type==="artist"&&<input className="field-input" aria-label="Artist" value={rule.name} onChange={event=>changeRule(idx,{...rule,name:event.target.value})}/>}<button type="button" className="icon-btn" aria-label="Remove rule" onClick={()=>update({conditions:draft.rules.conditions.filter((_,i)=>idx!==i)})}><Trash2 size={15}/></button></div>)}</div>
      <GlideSelect placeholder="Add a rule" placement="top" options={options(ruleNames)} value="" onChange={value=>update({conditions:[...draft.rules.conditions,newRule(value as SmartRule["type"])]})}/>
      <div className="smart-editor-options"><label>Sort<GlideSelect placement="top" options={options(sorts)} value={draft.rules.sort} onChange={value=>update({sort:value as SmartSort})}/></label><label>Limit<GlideSelect placement="top" options={[{value:"all",label:"No limit"},...[25,50,100,200,500].map(limit=>({value:String(limit),label:`${limit} songs`}))]} value={draft.rules.limit===null?"all":String(draft.rules.limit)} onChange={value=>update({limit:value==="all"?null:Number(value)})}/></label></div>
      <div className="settings-desc">{preview?.tracks.length ?? 0} songs match</div>
      <div className="playlist-edit-actions">{playlists.some(item=>item.id===draft.id)&&<button type="button" className="pill-btn" disabled={saving} onClick={()=>{if(window.confirm(`Delete ${draft.name}?`))void persist(playlists.filter(item=>item.id!==draft.id));}}><Trash2 size={14}/> Delete</button>}<button type="button" className="pill-btn" disabled={saving} onClick={()=>setDraft(null)}>Cancel</button><button type="submit" className="pill-btn primary" disabled={saving||!draft.name.trim()}>Save</button></div>
    </form></div>}
  </section>;
}
