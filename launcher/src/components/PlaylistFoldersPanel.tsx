import React, { useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  Copy,
  Folder,
  FolderPlus,
  Lock,
  Pencil,
  Pin,
  PinOff,
  Trash2,
} from "lucide-react";
import type { PlaylistFolder, PlaylistSummary } from "../types";
import { ShelfCard } from "./ShelfCard";

export interface PlaylistFoldersPanelProps {
  playlists: PlaylistSummary[];
  folders: PlaylistFolder[];
  activeSourceId?: string | null;
  playing?: boolean;
  spotifySyncByLocalId: Map<string, { owner_name?: string | null; folder_name?: string | null; cover_url?: string | null }>;
  onOpenPlaylist: (id: string, summary: PlaylistSummary) => void;
  onPlayPlaylist: (id: string) => void;
  onTogglePlay?: () => void;
  onCreateFolder: (name: string, parentId: string | null) => Promise<void>;
  onRenameFolder: (id: string, name: string) => Promise<void>;
  onDeleteFolder: (id: string) => Promise<void>;
  onMovePlaylistToFolder: (playlistId: string, folderId: string | null) => Promise<void>;
  onTogglePin: (playlistId: string, nextPinned: boolean) => Promise<void>;
  onReorderPlaylists: (playlistIds: string[]) => Promise<void>;
  onDuplicatePlaylist: (playlistId: string) => Promise<void>;
  onDeletePlaylist: (playlistId: string) => Promise<void>;
  onContextMenuPlaylist?: (e: React.MouseEvent, summary: PlaylistSummary) => void;
}

export const PlaylistFoldersPanel: React.FC<PlaylistFoldersPanelProps> = ({
  playlists,
  folders,
  activeSourceId = null,
  playing = false,
  spotifySyncByLocalId,
  onOpenPlaylist,
  onPlayPlaylist,
  onTogglePlay,
  onCreateFolder,
  onRenameFolder,
  onDeleteFolder,
  onMovePlaylistToFolder,
  onTogglePin,
  onReorderPlaylists,
  onDuplicatePlaylist,
  onDeletePlaylist,
  onContextMenuPlaylist,
}) => {
  const [selectedFolderId, setSelectedFolderId] = useState<string | "all" | "unfiled">("all");
  const [newFolderName, setNewFolderName] = useState("");
  const [newFolderParentId, setNewFolderParentId] = useState<string>("");
  const [renamingFolderId, setRenamingFolderId] = useState<string | null>(null);
  const [renameFolderDraft, setRenameFolderDraft] = useState("");
  const [collapsedFolders, setCollapsedFolders] = useState<Set<string>>(() => new Set());
  const [organizeMode, setOrganizeMode] = useState(false);
  const [sortBy, setSortBy] = useState<"custom" | "name" | "count" | "updated">("custom");
  const [sortDesc, setSortDesc] = useState(false);

  const toggleSort = (key: "custom" | "name" | "count" | "updated") => {
    if (sortBy === key) {
      setSortDesc((d) => !d);
    } else {
      setSortBy(key);
      setSortDesc(key === "updated" || key === "count");
    }
  };

  const folderById = useMemo(() => {
    const m = new Map<string, PlaylistFolder>();
    for (const f of folders) m.set(f.id, f);
    return m;
  }, [folders]);

  const childFoldersByParent = useMemo(() => {
    const m = new Map<string, PlaylistFolder[]>();
    for (const f of folders) {
      const key = f.parent_id && folderById.has(f.parent_id) ? f.parent_id : "__root__";
      const arr = m.get(key) ?? [];
      arr.push(f);
      m.set(key, arr);
    }
    for (const arr of m.values()) {
      arr.sort((a, b) => a.position - b.position);
    }
    return m;
  }, [folders, folderById]);

  const visiblePlaylists = useMemo(() => {
    if (selectedFolderId === "all") return playlists;
    if (selectedFolderId === "unfiled") {
      return playlists.filter((p) => !p.folder_id || !folderById.has(p.folder_id));
    }
    const ids = new Set<string>([selectedFolderId]);
    const queue = [selectedFolderId];
    while (queue.length > 0) {
      const cur = queue.shift()!;
      for (const child of childFoldersByParent.get(cur) ?? []) {
        if (!ids.has(child.id)) {
          ids.add(child.id);
          queue.push(child.id);
        }
      }
    }
    return playlists.filter((p) => p.folder_id && ids.has(p.folder_id));
  }, [playlists, selectedFolderId, folderById, childFoldersByParent]);

  const sortedPlaylists = useMemo(() => {
    if (sortBy === "custom") {
      return sortDesc ? [...visiblePlaylists].reverse() : visiblePlaylists;
    }
    const dir = sortDesc ? -1 : 1;
    return [...visiblePlaylists].sort((a, b) => {
      if (sortBy === "name") return a.name.localeCompare(b.name) * dir;
      if (sortBy === "count") return (a.track_count - b.track_count) * dir;
      return ((a.updated_at_ms ?? 0) - (b.updated_at_ms ?? 0)) * dir;
    });
  }, [visiblePlaylists, sortBy, sortDesc]);

  const pinnedPlaylists = useMemo(
    () => sortedPlaylists.filter((p) => p.pinned),
    [sortedPlaylists]
  );
  const regularPlaylists = useMemo(
    () => sortedPlaylists.filter((p) => !p.pinned),
    [sortedPlaylists]
  );

  const moveOrder = async (playlistId: string, delta: -1 | 1) => {
    const ids = playlists.map((p) => p.id);
    const idx = ids.indexOf(playlistId);
    const target = idx + delta;
    if (idx < 0 || target < 0 || target >= ids.length) return;
    const next = [...ids];
    const [item] = next.splice(idx, 1);
    next.splice(target, 0, item);
    await onReorderPlaylists(next);
  };

  const toggleCollapse = (id: string) => {
    setCollapsedFolders((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const renderFolderNodes = (parentKey: string, depth: number): React.ReactNode => {
    const nodes = childFoldersByParent.get(parentKey) ?? [];
    return nodes.map((f) => {
      const children = childFoldersByParent.get(f.id) ?? [];
      const isCollapsed = collapsedFolders.has(f.id);
      const isActive = selectedFolderId === f.id;
      return (
        <div key={f.id}>
          <div
            className="settings-row"
            style={{
              padding: "6px 10px",
              paddingLeft: 10 + depth * 18,
              borderRadius: 10,
              background: isActive ? "var(--surface-active, rgba(255,255,255,0.1))" : "transparent",
              gap: 8,
              alignItems: "center",
            }}
          >
            <button
              type="button"
              className="icon-btn"
              style={{ width: 22, height: 22, padding: 0 }}
              onClick={() => toggleCollapse(f.id)}
              disabled={children.length === 0}
              aria-label={isCollapsed ? "Expand folder" : "Collapse folder"}
            >
              {children.length > 0 ? (
                isCollapsed ? <ChevronRight size={13} /> : <ChevronDown size={13} />
              ) : (
                <Folder size={13} />
              )}
            </button>
            {renamingFolderId === f.id ? (
              <form
                style={{ display: "flex", gap: 6, flex: 1 }}
                onSubmit={async (e) => {
                  e.preventDefault();
                  const clean = renameFolderDraft.trim();
                  if (!clean) return;
                  await onRenameFolder(f.id, clean);
                  setRenamingFolderId(null);
                }}
              >
                <input
                  className="field-input"
                  style={{ height: 28, fontSize: 13 }}
                  value={renameFolderDraft}
                  onChange={(e) => setRenameFolderDraft(e.target.value)}
                  autoFocus
                />
                <button type="submit" className="pill-btn primary" style={{ height: 28, padding: "0 10px" }}>
                  Save
                </button>
              </form>
            ) : (
              <button
                type="button"
                onClick={() => setSelectedFolderId(f.id)}
                style={{
                  flex: 1,
                  textAlign: "left",
                  background: "transparent",
                  border: 0,
                  color: "inherit",
                  cursor: "pointer",
                  fontSize: 13.5,
                  fontWeight: isActive ? 600 : 500,
                  padding: "2px 0",
                }}
              >
                {f.name}
                <span style={{ opacity: 0.55, marginLeft: 8, fontSize: 12 }}>
                  {f.playlist_count}
                </span>
              </button>
            )}
            <button
              type="button"
              className="icon-btn"
              title="Rename folder"
              onClick={() => {
                setRenamingFolderId(f.id);
                setRenameFolderDraft(f.name);
              }}
            >
              <Pencil size={13} />
            </button>
            <button
              type="button"
              className="icon-btn"
              title="Delete folder (keeps playlists)"
              onClick={async () => {
                await onDeleteFolder(f.id);
                if (selectedFolderId === f.id) setSelectedFolderId("all");
              }}
            >
              <Trash2 size={13} />
            </button>
          </div>
          {!isCollapsed && children.length > 0 && renderFolderNodes(f.id, depth + 1)}
        </div>
      );
    });
  };

  const renderCard = (p: PlaylistSummary, idx: number, list: PlaylistSummary[]) => {
    const spMeta = spotifySyncByLocalId.get(p.id);
    const owner = p.owner_name || spMeta?.owner_name;
    const folderLabel = (p.folder_id ? folderById.get(p.folder_id)?.name : null) || p.folder_name || spMeta?.folder_name;
    const isSpotify = p.source === "spotify" || Boolean(spMeta);
    const editable = p.is_editable !== false;

    const isPlayingSource = activeSourceId === `playlist:${p.id}`;

    return (
      <div key={p.id} style={{ display: "flex", flexDirection: "column", gap: 6 }}>
        <ShelfCard
          title={p.name}
          subtitle={[
            p.pinned ? "Pinned" : null,
            folderLabel,
            isSpotify && owner ? `by ${owner}` : null,
            `${p.track_count} songs`,
            !editable ? "Read-only" : null,
          ]
            .filter(Boolean)
            .join(" · ")}
          coverUrl={p.cover_url || spMeta?.cover_url}
          collageUrls={p.collage_urls}
          active={isPlayingSource}
          playing={playing}
          sizePx={480}
          onOpen={() => onOpenPlaylist(p.id, p)}
          onPlay={() => onPlayPlaylist(p.id)}
          onTogglePlay={onTogglePlay}
          onContextMenu={(e) => onContextMenuPlaylist?.(e, p)}
        />
        {organizeMode && (
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              gap: 4,
              padding: "4px 6px",
              borderRadius: 10,
              background: "var(--surface-soft, rgba(255,255,255,0.05))",
            }}
          >
            <button
              type="button"
              className="icon-btn"
              title={p.pinned ? "Unpin playlist" : "Pin to top"}
              onClick={() => onTogglePin(p.id, !p.pinned)}
            >
              {p.pinned ? <PinOff size={13} /> : <Pin size={13} />}
            </button>
            <button
              type="button"
              className="icon-btn"
              title="Move up"
              disabled={idx === 0}
              onClick={() => moveOrder(p.id, -1)}
            >
              <ArrowUp size={13} />
            </button>
            <button
              type="button"
              className="icon-btn"
              title="Move down"
              disabled={idx === list.length - 1}
              onClick={() => moveOrder(p.id, 1)}
            >
              <ArrowDown size={13} />
            </button>
            <select
              aria-label={`Folder for ${p.name}`}
              className="field-input"
              style={{ height: 26, fontSize: 12, padding: "0 6px", flex: 1, minWidth: 90 }}
              value={p.folder_id ?? ""}
              onChange={(e) => onMovePlaylistToFolder(p.id, e.target.value || null)}
            >
              <option value="">No folder</option>
              {folders.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.name}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="icon-btn"
              title="Duplicate playlist"
              onClick={() => onDuplicatePlaylist(p.id)}
            >
              <Copy size={13} />
            </button>
            {editable ? (
              <button
                type="button"
                className="icon-btn"
                title="Delete playlist"
                onClick={() => onDeletePlaylist(p.id)}
              >
                <Trash2 size={13} />
              </button>
            ) : (
              <span title="Read-only playlist" style={{ opacity: 0.6, padding: "0 4px" }}>
                <Lock size={12} />
              </span>
            )}
          </div>
        )}
      </div>
    );
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 18 }}>
      {/* Folders & quick filters bar */}
      <div
        className="settings-group"
        style={{ padding: 14, display: "flex", flexDirection: "column", gap: 10 }}
      >
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10, flexWrap: "wrap" }}>
          <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <button
              type="button"
              className={`pill-btn${selectedFolderId === "all" ? " primary" : ""}`}
              onClick={() => setSelectedFolderId("all")}
            >
              All ({playlists.length})
            </button>
            <button
              type="button"
              className={`pill-btn${selectedFolderId === "unfiled" ? " primary" : ""}`}
              onClick={() => setSelectedFolderId("unfiled")}
            >
              Unfiled
            </button>
            {folders.length > 0 && selectedFolderId !== "all" && selectedFolderId !== "unfiled" && (
              <span className="quality-pill">
                {folderById.get(selectedFolderId)?.name ?? "Folder"}
              </span>
            )}
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
            {([
              ["custom", "Order"],
              ["name", "Name"],
              ["count", "Songs"],
              ["updated", "Updated"],
            ] as Array<["custom" | "name" | "count" | "updated", string]>).map(([k, label]) => (
              <button
                key={k}
                type="button"
                className={`pill-btn${sortBy === k ? " primary" : ""}`}
                style={{ height: 28, padding: "0 10px", fontSize: 12 }}
                onClick={() => toggleSort(k)}
              >
                {label}
                {sortBy === k ? (sortDesc ? " ↓" : " ↑") : ""}
              </button>
            ))}
            <button
              type="button"
              className={`pill-btn${organizeMode ? " primary" : ""}`}
              style={{ height: 28, padding: "0 12px", fontSize: 12 }}
              onClick={() => setOrganizeMode((v) => !v)}
            >
              {organizeMode ? "Done" : "Organize"}
            </button>
          </div>
        </div>

        {folders.length > 0 && (
          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            {renderFolderNodes("__root__", 0)}
          </div>
        )}

        <form
          onSubmit={async (e) => {
            e.preventDefault();
            const clean = newFolderName.trim();
            if (!clean) return;
            await onCreateFolder(clean, newFolderParentId || null);
            setNewFolderName("");
            setNewFolderParentId("");
          }}
          style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}
        >
          <input
            className="field-input"
            style={{ maxWidth: 240, height: 34 }}
            placeholder="New folder name"
            value={newFolderName}
            onChange={(e) => setNewFolderName(e.target.value)}
          />
          {folders.length > 0 && (
            <select
              className="field-input"
              style={{ maxWidth: 190, height: 34 }}
              value={newFolderParentId}
              onChange={(e) => setNewFolderParentId(e.target.value)}
            >
              <option value="">Top-level folder</option>
              {folders.map((f) => (
                <option key={f.id} value={f.id}>
                  Inside {f.name}
                </option>
              ))}
            </select>
          )}
          <button type="submit" className="pill-btn" style={{ height: 34 }}>
            <FolderPlus size={14} />
            <span>Create folder</span>
          </button>
        </form>
      </div>

      {pinnedPlaylists.length > 0 && (
        <section>
          <h2 className="section-heading">Pinned</h2>
          <div className="shelf-grid">
            {pinnedPlaylists.map((p, i) => renderCard(p, i, pinnedPlaylists))}
          </div>
        </section>
      )}

      <section>
        {pinnedPlaylists.length > 0 && (
          <h2 className="section-heading">
            {selectedFolderId === "all"
              ? "All playlists"
              : selectedFolderId === "unfiled"
              ? "Unfiled playlists"
              : folderById.get(selectedFolderId)?.name ?? "Playlists"}
          </h2>
        )}
        {regularPlaylists.length === 0 && pinnedPlaylists.length === 0 ? (
          <p className="settings-desc" style={{ padding: "12px 0" }}>
            No playlists in this folder yet. Switch to Organize to move playlists here.
          </p>
        ) : (
          <div className="shelf-grid">
            {regularPlaylists.map((p, i) => renderCard(p, i, regularPlaylists))}
          </div>
        )}
      </section>
    </div>
  );
};
