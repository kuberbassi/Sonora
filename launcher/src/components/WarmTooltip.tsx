import React from "react";

interface WarmTooltipProps {
  label: string;
  children: React.ReactNode;
  placement?: "top" | "bottom";
}

/**
 * Lightweight animated glass tooltip pill replacing coarse browser `title` boxes on hover.
 */
export const WarmTooltip: React.FC<WarmTooltipProps> = ({
  label,
  children,
  placement = "top",
}) => (
  <span className={`warm-tooltip-wrap placement-${placement}`}>
    {children}
    <span className="warm-tooltip-bubble" role="tooltip">
      {label}
    </span>
  </span>
);
