import React from "react";
import { api } from "../../api";
import { regionOptions } from "../../regions";
import { cleanShelfArtist, isArtistCard } from "../../utils/appHelpers";
import { GlideSelect } from "../GlideSelect";
import { PageHeader } from "../PageChrome";
import { ShelfCard } from "../ShelfCard";
import { ShelfSection } from "../ShelfSection";
import type { BrowsePage, ShelfItem } from "../../types";

type ExploreViewProps = {
  navigation: React.ReactNode;
  chartsCountry: string;
  explorePage: BrowsePage | null;
  onChangeChartsCountry: (code: string) => void;
  onOpenCharts: (title: string, page: BrowsePage) => void;
  onOpenBrowse: (title: string, browseId: string, params?: string | null) => void;
  onOpenCollectionMenu: (e: React.MouseEvent, item: ShelfItem) => void;
  onOpenShelfItem: (item: ShelfItem) => void;
  onPlayShelfItem: (item: ShelfItem) => void;
  onNotify: (msg: string) => void;
};

export const ExploreView: React.FC<ExploreViewProps> = ({
  navigation,
  chartsCountry,
  explorePage,
  onChangeChartsCountry,
  onOpenCharts,
  onOpenBrowse,
  onOpenCollectionMenu,
  onOpenShelfItem,
  onPlayShelfItem,
  onNotify,
}) => (
  <div className="view-enter">
    <PageHeader
      title="Explore"
      tabs={navigation}
      actions={
        <>
          <button
            type="button"
            className="pill-btn"
            onClick={() => onOpenBrowse("Mixed for you", "FEmusic_mixed_for_you")}
          >
            Mixed for you
          </button>
          <GlideSelect
            align="right"
            value={chartsCountry}
            options={[
              ...regionOptions.map((region) => ({ ...region, label: `Charts: ${region.label}` })),
              { value: "ZZ", label: "Charts: Global" },
            ]}
            onChange={async (cc) => {
              onChangeChartsCountry(cc);
              try {
                const charts = await api.fetchYtmCharts(cc);
                onOpenCharts(`Charts (${cc === "ZZ" ? "Global" : cc})`, charts);
              } catch (e) {
                onNotify(String(e));
              }
            }}
          />
        </>
      }
    />

    {explorePage?.moods && explorePage.moods.length > 0 && (
      <section className="section-block">
        <h2 className="section-heading">Moods and genres</h2>
        <div className="mood-pill-grid">
          {explorePage.moods.slice(0, 18).map((m, mi) => {
            const stripeHex = m.color_stripe
              ? `#${(m.color_stripe & 0x00ffffff).toString(16).padStart(6, "0")}`
              : "rgba(255,255,255,0.45)";
            return (
              <button
                key={`${m.label}-${mi}`}
                type="button"
                className="mood-pill"
                onClick={() => onOpenBrowse(m.label, m.browse_id, m.params)}
              >
                <span className="mood-pill-bar" style={{ background: stripeHex }} />
                <span className="track-title">{m.label}</span>
              </button>
            );
          })}
        </div>
      </section>
    )}

    {explorePage?.sections.map((sec, i) => (
      <ShelfSection key={`${sec.title}-${i}`} title={sec.title || "Charts"} layout="carousel">
        {sec.items.map((item, j) => {
          const artistCard = isArtistCard(item);
          return (
            <ShelfCard
              key={`${item.title}-${j}`}
              title={item.title}
              onContextMenu={(e) => onOpenCollectionMenu(e, item)}
              subtitle={item.subtitle}
              coverUrl={item.thumbnail_url}
              videoId={item.video_id}
              fallbackArtist={cleanShelfArtist(item.subtitle) || item.subtitle}
              round={artistCard}
              artistFallback={artistCard}
              sizePx={480}
              onOpen={() => onOpenShelfItem(item)}
              onPlay={() => onPlayShelfItem(item)}
            />
          );
        })}
      </ShelfSection>
    ))}
  </div>
);
