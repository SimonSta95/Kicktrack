import type { ReactNode } from "react";
import "./page-layout.css";

/** Row with the key figures of a page. */
export function MetricStrip({ children }: { children: ReactNode }) {
  return <div className="metric-strip">{children}</div>;
}

export function Metric({ icon, label, value, hint, tone = "neutral" }: {
  icon?: ReactNode;
  label: string;
  value: string;
  hint?: string;
  /** Becomes the class `is-<tone>` of the value. */
  tone?: string;
}) {
  return (
    <div className="metric-strip__item">
      <span>{icon}{label}</span>
      <strong className={`is-${tone}`} title={value}>{value}</strong>
      {hint ? <small>{hint}</small> : null}
    </div>
  );
}
