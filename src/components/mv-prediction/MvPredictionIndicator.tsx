import { useId, useState } from "react";
import { createPortal } from "react-dom";
import { Clock10 } from "lucide-react";
import type { MvPrediction, MvPredictionQuality } from "../../features/analytics/mv-prediction";
import { useFloatingPanel } from "@/hooks/use-floating-panel";
import { formatCompactCurrency, formatCurrency, formatNumber, formatSignedCompactCurrency, formatSignedCurrency, toneOf } from "@/lib/format";
import "./mv-prediction-indicator.css";

const CONFIDENCE_LABEL: Record<string, string> = { HOCH: "Sicher", MITTEL: "Eher sicher", UNSICHER: "Unsicher" };

export function MvPredictionIndicator({ prediction, quality, detail = false }: { prediction?: MvPrediction; quality?: MvPredictionQuality; detail?: boolean }) {
  const [open, setOpen] = useState(false);
  const { triggerRef, panelRef, panelStyle } = useFloatingPanel(open);
  const popoverId = useId();

  if (!prediction || prediction.delta == null) return <span className="mv-prediction-empty">—</span>;
  const tone = toneOf(prediction.delta);
  const content = <>
    {detail ? null : <div className="mv-prediction-popover__eyebrow">Prognose für 22 Uhr</div>}
    <div className={`mv-prediction-popover__headline tone-${tone}`}><Clock10 size={17}/>{formatSignedCurrency(prediction.delta)}</div>
    {prediction.expectedValue != null ? <div className="mv-prediction-popover__value">Erwarteter MW <strong>{formatCurrency(prediction.expectedValue)}</strong></div> : null}
    {prediction.lowDelta != null && prediction.highDelta != null ? <div className="mv-prediction-popover__range"><span>Erfahrungsbereich</span><strong>{formatSignedCurrency(prediction.lowDelta)} bis {formatSignedCurrency(prediction.highDelta)}</strong></div> : null}
    <div className="mv-prediction-popover__meta"><span className={`confidence confidence--${prediction.confidence.toLowerCase()}`}>{CONFIDENCE_LABEL[prediction.confidence] ?? prediction.confidence}</span><span>{prediction.sampleCount} Vergleichsfälle</span><span>{prediction.historyDays} Tage Verlauf</span></div>
    {quality && quality.evaluatedCount > 0 ? <div className="mv-prediction-popover__quality"><span>{quality.fromBacktest ? "Treffer im Rückblick-Test" : "Bisherige Treffer"}</span><strong>{quality.directionHitRate == null ? "—" : `${Math.round(quality.directionHitRate * 100)} % richtige Richtung`} · {quality.mae == null ? "Abweichung unbekannt" : `Ø ${formatCompactCurrency(quality.mae)} daneben`}</strong>{quality.intervalCoverage != null ? <small>Wert lag zu {Math.round(quality.intervalCoverage * 100)} % im Erfahrungsbereich · {quality.fromBacktest ? `${formatNumber(quality.evaluatedCount)} Prüfungen` : `letzte ${formatNumber(quality.evaluatedCount)} Prognosen`}</small> : null}</div> : null}
  </>;

  if (detail) return <div className="mv-prediction-detail">{content}</div>;

  return <>
    <button
      ref={triggerRef}
      type="button"
      className={`mv-prediction-trigger tone-${tone}`}
      aria-expanded={open}
      aria-controls={popoverId}
      onClick={(event) => { event.stopPropagation(); setOpen((value) => !value); }}
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocus={() => setOpen(true)}
      onBlur={() => setOpen(false)}
    >
      <Clock10 size={16}/><span>{formatSignedCompactCurrency(prediction.delta)}</span>
    </button>
    {open ? createPortal(<div ref={panelRef} id={popoverId} className="mv-prediction-popover" style={panelStyle} role="dialog" onClick={(event)=>event.stopPropagation()}>{content}</div>, document.body) : null}
  </>;
}
