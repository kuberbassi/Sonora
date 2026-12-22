import type { ReactNode } from "react";

export function PageHeader({ title, description, tabs, actions }: { title:string; description?:ReactNode; tabs?:ReactNode; actions?:ReactNode }) {
  return <header className="page-header"><div className="page-header-main"><div className="page-heading"><h1 className="hero-title">{title}</h1>{description && <p>{description}</p>}</div>{actions && <div className="page-header-actions">{actions}</div>}</div>{tabs && <div className="page-header-tabs">{tabs}</div>}</header>;
}

export function EmptyState({ icon, title, description, action, compact = false }: { icon:ReactNode; title:string; description?:ReactNode; action?:ReactNode; compact?:boolean }) {
  return <div className={`sonora-empty${compact ? " is-compact" : ""}`}><div className="sonora-empty-icon" aria-hidden="true">{icon}</div><h3>{title}</h3>{description && <p>{description}</p>}{action && <div className="sonora-empty-actions">{action}</div>}</div>;
}
