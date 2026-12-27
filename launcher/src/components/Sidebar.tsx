import React from "react";
import { Plus, Settings } from "lucide-react";
import { CoverArt } from "./CoverArt";
import { WaveformBars } from "./TransportGlyphs";
import type { PlaylistSummary, SpotifySyncLink } from "../types";

export type SidebarNavItem = {
  key: string;
  label: string;
  active: boolean;
  icon: React.ReactNode;
};

export type SidebarProps = {
  collapsed: boolean;
  primaryNavItems: SidebarNavItem[];
  libraryNavItems: SidebarNavItem[];
  sidebarPlaylists: PlaylistSummary[];
  activePlaylistId: string | null;
  effectiveContextId: string | null;
  effectivePlaying: boolean;
  spotifySyncByLocalId: Map<string, SpotifySyncLink>;
  settingsActive: boolean;
  onNavClick: (key: string) => void;
  onCreatePlaylist: () => void;
  onOpenPlaylist: (playlist: PlaylistSummary) => void;
  onOpenSettings: () => void;
};

export const Sidebar: React.FC<SidebarProps> = ({
  collapsed,
  primaryNavItems,
  libraryNavItems,
  sidebarPlaylists,
  activePlaylistId,
  effectiveContextId,
  effectivePlaying,
  spotifySyncByLocalId,
  settingsActive,
  onNavClick,
  onCreatePlaylist,
  onOpenPlaylist,
  onOpenSettings,
}) => (
  <aside className={`sidebar-rail${collapsed ? " collapsed" : ""}`}>
    <div className="sidebar-static-groups">
      <div className="nav-group">
        {primaryNavItems.map((item) => (
          <button
            key={item.key}
            type="button"
            className={`nav-row${item.active ? " active" : ""}`}
            title={item.label}
            onClick={() => onNavClick(item.key)}
          >
            <span className="nav-icon-box">{item.icon}</span>
            {!collapsed && <span className="nav-label">{item.label}</span>}
          </button>
        ))}
      </div>

      <div className="nav-group">
        {!collapsed && <div className="nav-group-title">Library</div>}
        {libraryNavItems.map((item) => (
          <button
            key={item.key}
            type="button"
            className={`nav-row${item.active ? " active" : ""}`}
            title={item.label}
            onClick={() => onNavClick(item.key)}
          >
            <span className="nav-icon-box">{item.icon}</span>
            {!collapsed && <span className="nav-label">{item.label}</span>}
          </button>
        ))}
      </div>
    </div>

    <div className="sidebar-playlists-section">
      {!collapsed && (
        <div className="sidebar-playlists-head">
          <span className="sidebar-playlists-head-title">Playlists</span>
          <button
            type="button"
            className="sidebar-playlists-add"
            title="New playlist"
            aria-label="New playlist"
            onClick={onCreatePlaylist}
          >
            <Plus size={13} />
          </button>
        </div>
      )}
      <div className="sidebar-playlists-scroll">
        {sidebarPlaylists.map((p) => {
          const isActive = activePlaylistId === p.id;
          const isPlayingSource = effectiveContextId === `playlist:${p.id}`;
          const spCover = spotifySyncByLocalId.get(p.id)?.cover_url;
          return (
            <button
              key={p.id}
              type="button"
              className={`sidebar-pl-row${isActive ? " active" : ""}${isPlayingSource ? " is-playing-source" : ""}`}
              title={`${p.name} · ${p.track_count} songs`}
              onClick={() => onOpenPlaylist(p)}
            >
              <CoverArt
                src={p.cover_url || spCover}
                collageUrls={p.collage_urls}
                className="sidebar-pl-thumb"
                sizePx={120}
              />
              {!collapsed && <span className="sidebar-pl-name">{p.name}</span>}
              {!collapsed && isPlayingSource && <WaveformBars playing={effectivePlaying} size="sm" />}
            </button>
          );
        })}
      </div>
    </div>

    <div className="sidebar-footer">
      <button
        type="button"
        className={`nav-row${settingsActive ? " active" : ""}`}
        title="Settings"
        onClick={onOpenSettings}
      >
        <span className="nav-icon-box">
          <Settings size={15} strokeWidth={1.7} />
        </span>
        {!collapsed && <span className="nav-label">Settings</span>}
      </button>
    </div>
  </aside>
);
