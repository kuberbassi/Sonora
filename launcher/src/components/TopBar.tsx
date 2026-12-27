import React from "react";
import {
  ChevronLeft,
  ListMusic,
  Minus,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Square,
  User,
  UsersRound,
  X,
} from "lucide-react";
import { SonoraMark } from "../SonoraMark";
import type { AccountProfile, AppConfig, IntegrationsStatus } from "../types";

export type TopBarProps = {
  profile: AccountProfile | null;
  integrations: IntegrationsStatus | null;
  config: AppConfig | null;
  collapsed: boolean;
  canGoBack: boolean;
  searchActive: boolean;
  searchQuery: string;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  sleepRemainingMin: number | null;
  inspectorOpen: boolean;
  panelKind: "inspector" | "together";
  roomActive: boolean;
  onToggleAccount: () => void;
  onNavigateHome: () => void;
  onToggleSidebar: () => void;
  onGoBack: () => void;
  onFocusSearch: () => void;
  onSearchChange: (value: string) => void;
  onSearchSubmit: (value: string) => void;
  onToggleSleepPopover: () => void;
  onTogglePanel: (kind: "inspector" | "together") => void;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
};

export const TopBar: React.FC<TopBarProps> = ({
  profile,
  integrations,
  config,
  collapsed,
  canGoBack,
  searchActive,
  searchQuery,
  searchInputRef,
  sleepRemainingMin,
  inspectorOpen,
  panelKind,
  roomActive,
  onToggleAccount,
  onNavigateHome,
  onToggleSidebar,
  onGoBack,
  onFocusSearch,
  onSearchChange,
  onSearchSubmit,
  onToggleSleepPopover,
  onTogglePanel,
  onMinimize,
  onToggleMaximize,
  onClose,
}) => (
  <header className="top-strip" data-tauri-drag-region>
    <div className="top-left">
      <button
        type="button"
        className="avatar-btn"
        title={
          profile
            ? `${profile.name} (${profile.handle || "YouTube Music"})`
            : integrations?.ytm_signed_in
            ? "YouTube Music connected"
            : "Sign in or pair phone"
        }
        onClick={onToggleAccount}
      >
        {profile?.avatar_url ? (
          <img className="avatar-photo" src={profile.avatar_url} alt="" />
        ) : (
          <User size={15} />
        )}
        {integrations?.ytm_signed_in && <span className="status-dot-live" />}
      </button>

      <button type="button" className="brand-pill" onClick={onNavigateHome}>
        <SonoraMark size={18} />
        <span className="brand-word">Sonora</span>
      </button>

      <button
        type="button"
        className="glass-circle-btn"
        title={collapsed ? "Expand sidebar" : "Collapse sidebar"}
        onClick={onToggleSidebar}
      >
        {collapsed ? <PanelLeftOpen size={15} /> : <PanelLeftClose size={15} />}
      </button>

      {canGoBack && (
        <button type="button" className="glass-circle-btn" title="Back" onClick={onGoBack}>
          <ChevronLeft size={15} />
        </button>
      )}
    </div>

    <form
      className="top-search-form"
      onClick={onFocusSearch}
      onSubmit={(e) => {
        e.preventDefault();
        onSearchSubmit(searchQuery);
      }}
    >
      <Search size={14} />
      <input
        ref={searchInputRef}
        className="top-search-input"
        placeholder="Search songs, albums, artists"
        value={searchActive ? searchQuery : ""}
        spellCheck={false}
        onFocus={onFocusSearch}
        onChange={(e) => onSearchChange(e.target.value)}
      />
      <kbd className="keycap">Ctrl K</kbd>
    </form>

    <div className="top-right">
      {sleepRemainingMin !== null && (
        <button type="button" className="chip active" onClick={onToggleSleepPopover}>
          <Moon size={13} />
          <span>{sleepRemainingMin}m</span>
        </button>
      )}

      <button
        type="button"
        className={`glass-circle-btn${inspectorOpen && panelKind === "together" ? " active" : ""}${roomActive ? " room-active" : ""}`}
        title="Listen together"
        aria-label="Listen together"
        aria-pressed={inspectorOpen && panelKind === "together"}
        onClick={() => onTogglePanel("together")}
      >
        <UsersRound size={14} strokeWidth={1.65} />
      </button>
      <button
        type="button"
        className={`glass-circle-btn${inspectorOpen && panelKind === "inspector" ? " active" : ""}`}
        title="Queue and player panels"
        aria-label="Queue and player panels"
        aria-pressed={inspectorOpen && panelKind === "inspector"}
        onClick={() => onTogglePanel("inspector")}
      >
        <ListMusic size={14} strokeWidth={1.65} />
      </button>

      {config?.window_controls === "MacOsTrafficLights" ? (
        <div className="mac-dots">
          <button
            type="button"
            className="mac-dot zoom"
            title="Maximize"
            onClick={(e) => {
              e.currentTarget.blur();
              onToggleMaximize();
            }}
          >
            +
          </button>
          <button
            type="button"
            className="mac-dot min"
            title="Minimize"
            onClick={(e) => {
              e.currentTarget.blur();
              onMinimize();
            }}
          >
            −
          </button>
          <button
            type="button"
            className="mac-dot close"
            title="Close"
            onClick={(e) => {
              e.currentTarget.blur();
              onClose();
            }}
          >
            ×
          </button>
        </div>
      ) : (
        <div className="win-buttons">
          <button
            type="button"
            className="win-btn"
            title="Minimize"
            onClick={(e) => {
              e.currentTarget.blur();
              onMinimize();
            }}
          >
            <Minus size={14} />
          </button>
          <button
            type="button"
            className="win-btn"
            title="Maximize"
            onClick={(e) => {
              e.currentTarget.blur();
              onToggleMaximize();
            }}
          >
            <Square size={12} />
          </button>
          <button
            type="button"
            className="win-btn close"
            title="Close"
            onClick={(e) => {
              e.currentTarget.blur();
              onClose();
            }}
          >
            <X size={14} />
          </button>
        </div>
      )}
    </div>
  </header>
);
