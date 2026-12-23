import { useState } from "react";
import { createPortal } from "react-dom";
import type { MarketDynamics } from "../../features/analytics/player-analytics";
import { useFloatingPanel } from "@/hooks/use-floating-panel";
import { TrendGlyph } from "./TrendGlyph";
import "./market-dynamics.css";

type Props = {
  dynamics: MarketDynamics | undefined;
  detail?: boolean;
};

export function MarketDynamicsIndicator({ dynamics, detail = false }: Props) {
  const value = dynamics ?? fallbackDynamics();
  const [open, setOpen] = useState(false);
  const [locked, setLocked] = useState(false);
  const { triggerRef, panelRef, panelStyle } = useFloatingPanel(open);

  if (detail) {
    return (
      <span className={`market-dynamics market-dynamics--detail tone-${value.tone}`}>
        <TrendGlyph code={value.code} size={20} />
        <span>{value.label}</span>
      </span>
    );
  }

  const popover = open ? (
    <div ref={panelRef} className="market-dynamics-popover" style={panelStyle} role="dialog" aria-label="Marktwert-Dynamik">
      <div className="market-dynamics-popover__head">
        <span className={`market-dynamics__icon tone-${value.tone}`}><TrendGlyph code={value.code} size={20} /></span>
        <div><small>MW-Dynamik</small><strong>{value.label}</strong></div>
      </div>
      <p>{value.reason}</p>
      {value.recentSteps.length ? (
        <div className="market-dynamics-popover__steps">
          <small>Letzte Marktwert-Updates</small>
          <div>{value.recentSteps.slice(-5).map((step, index) => <span className={step > 0 ? "is-positive" : step < 0 ? "is-negative" : ""} key={`${step}-${index}`}>{formatStep(step)}</span>)}</div>
        </div>
      ) : null}
    </div>
  ) : null;

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className={`market-dynamics__trigger tone-${value.tone}`}
        aria-label={`MW-Dynamik: ${value.label}`}
        aria-expanded={open}
        onMouseEnter={() => setOpen(true)}
        onMouseLeave={() => { if (!locked) setOpen(false); }}
        onFocus={() => setOpen(true)}
        onBlur={() => { if (!locked) setOpen(false); }}
        onClick={(event) => {
          event.stopPropagation();
          setLocked((current) => {
            const next = !current;
            setOpen(next);
            return next;
          });
        }}
      >
        <TrendGlyph code={value.code} size={18} />
      </button>
      {popover ? createPortal(popover, document.body) : null}
    </>
  );
}

function fallbackDynamics(): MarketDynamics {
  return {
    code: "UNKNOWN",
    label: "Zu wenig Daten",
    tone: "neutral",
    reason: "Für eine belastbare Dynamik fehlen noch tägliche Marktwert-Schritte.",
    recentSteps: [],
    recentVelocity: null,
    olderVelocity: null,
    streak: 0,
  };
}

function formatStep(value: number) {
  const sign = value > 0 ? "+" : "";
  const abs = Math.abs(value);
  if (abs >= 1_000_000) return `${sign}${(value / 1_000_000).toLocaleString("de-DE", { maximumFractionDigits: 2 })} Mio.`;
  if (abs >= 1_000) return `${sign}${Math.round(value / 1_000).toLocaleString("de-DE")}k`;
  return `${sign}${value.toLocaleString("de-DE")}`;
}
