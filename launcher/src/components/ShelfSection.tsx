import React, { useCallback, useEffect, useRef, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";

export const ShelfSection: React.FC<{
  title: string;
  subtitle?: string;
  layout?: "carousel" | "grid";
  action?: React.ReactNode;
  children: React.ReactNode;
}> = ({ title, subtitle, layout = "carousel", action, children }) => {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const [canLeft, setCanLeft] = useState(false);
  const [canRight, setCanRight] = useState(false);

  const syncScrollBounds = useCallback(() => {
    const el = trackRef.current;
    if (!el || layout !== "carousel") {
      setCanLeft(false);
      setCanRight(false);
      return;
    }
    const maxScroll = Math.max(0, el.scrollWidth - el.clientWidth);
    setCanLeft(el.scrollLeft > 6);
    setCanRight(maxScroll - el.scrollLeft > 6);
  }, [layout]);

  useEffect(() => {
    syncScrollBounds();
    const observer = new ResizeObserver(syncScrollBounds);
    if (trackRef.current) observer.observe(trackRef.current);
    return () => observer.disconnect();
  }, [syncScrollBounds, children]);

  const scrollByStep = (dir: -1 | 1) => {
    const el = trackRef.current;
    if (!el) return;
    const step = Math.max(320, Math.round(el.clientWidth * 0.72));
    el.scrollBy({ left: dir * step, behavior: "smooth" });
  };

  const cards = React.Children.toArray(children);
  if (cards.length === 0) return null;

  return (
    <section className="section-block">
      <div className="section-head">
        <div>
          <h2 className="section-heading">{title}</h2>
          {subtitle && <div className="section-sub">{subtitle}</div>}
        </div>
        <div className="shelf-navigation">
          {action}
          {layout === "carousel" && (canLeft || canRight) && <>
            <button type="button" className="shelf-nav-btn" disabled={!canLeft} aria-label={`Scroll ${title} left`} onClick={() => scrollByStep(-1)}><ChevronLeft size={17} /></button>
            <button type="button" className="shelf-nav-btn" disabled={!canRight} aria-label={`Scroll ${title} right`} onClick={() => scrollByStep(1)}><ChevronRight size={17} /></button>
          </>}
        </div>
      </div>

      {layout === "grid" ? (
        <div className="shelf-grid">{cards}</div>
      ) : (
        <div className="shelf-carousel-shell">
          <div
            ref={trackRef}
            className="shelf-carousel"
            onScroll={syncScrollBounds}
          >
            {cards}
          </div>
        </div>
      )}
    </section>
  );
};
