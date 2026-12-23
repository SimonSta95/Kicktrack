import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { BarChart3 } from "lucide-react";
import { useFloatingPanel } from "@/hooks/use-floating-panel";
import { formatCompact, formatCurrency, formatDayMonth, formatSignedPercent } from "@/lib/format";
import type { LeaguePurchasePriceStat } from "./league-price-api";
import "./league-price.css";

type Props = {
  stat: LeaguePurchasePriceStat | undefined;
  loading?: boolean;
};

export function LeaguePriceIndicator({ stat, loading = false }: Props) {
  const [open, setOpen] = useState(false);
  const { triggerRef, panelRef, panelStyle } = useFloatingPanel(open);

  const enoughData = Boolean(stat && stat.sampleCount >= 3 && stat.typicalPrice != null);
  const value = enoughData ? formatCompact(stat!.typicalPrice!) : loading ? "…" : "—";

  useEffect(() => {
    if (!open) return;
    const close = (event: PointerEvent) => {
      const target = event.target as Node;
      if (triggerRef.current?.contains(target) || panelRef.current?.contains(target)) return;
      setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, [open, panelRef, triggerRef]);

  return <>
    <button
      ref={triggerRef}
      type="button"
      className={`league-price-trigger${enoughData ? " has-data" : ""}`}
      onClick={(event) => { event.stopPropagation(); setOpen((value) => !value); }}
      aria-expanded={open}
      aria-label="Ligatypischen Kaufpreis anzeigen"
    >
      <span>{value}</span>
      {enoughData ? <small>{formatSignedPercent(stat!.medianPremiumPct)}</small> : null}
    </button>
    {open ? createPortal(
      <div
        ref={panelRef}
        className="league-price-popover"
        style={panelStyle}
        onClick={(event) => event.stopPropagation()}
      >
        <div className="league-price-popover__head">
          <div><BarChart3 size={14}/><span>LIGATYPISCHER KAUFPREIS</span></div>
          <strong>{enoughData ? formatCurrency(stat!.typicalPrice!) : "Zu wenig Daten"}</strong>
        </div>
        {!stat || stat.sampleCount === 0 ? <p className="league-price-popover__empty">Für diese Liga liegen noch keine auswertbaren Käufe mit historischem Marktwert vor.</p> : <>
          <div className="league-price-popover__metrics">
            <Metric label="Typischer Aufpreis" value={formatSignedPercent(stat.medianPremiumPct)} />
            <Metric label="Ø Aufpreis" value={formatSignedPercent(stat.averagePremiumPct)} />
            <Metric label="Günstige Käufe" value={formatSignedPercent(stat.p25PremiumPct)} />
            <Metric label="Teure Käufe" value={formatSignedPercent(stat.p75PremiumPct)} />
            <Metric label="Üblicher Preis" value={stat.typicalPriceLow != null && stat.typicalPriceHigh != null ? `${formatCompact(stat.typicalPriceLow)} – ${formatCompact(stat.typicalPriceHigh)}` : "—"} />
          </div>
          <p className="league-price-popover__basis">
            {stat.usedSegment
              ? `${stat.sampleCount} Käufe in deiner Liga mit ähnlichem Marktwert.`
              : `${stat.sampleCount} Käufe in deiner Liga${stat.segmentSampleCount > 0 ? ` · nur ${stat.segmentSampleCount} im ähnlichen MW-Bereich` : ""}.`}
            {stat.sampleCount < 5 ? " Für eine sichere Aussage sind das noch zu wenige." : " Die Hälfte aller Käufe liegt zwischen „günstig“ und „teuer“."}
          </p>
          {stat.examples.length ? <div className="league-price-popover__examples">
            <span>LETZTE KÄUFE</span>
            {stat.examples.map((example, index) => <div key={`${example.playerId}-${example.transferredAt}-${index}`}>
              <div><strong>{example.playerName}</strong><small>{formatDayMonth(example.transferredAt)}</small></div>
              <div><span>{formatCompact(example.marketValue)} → {formatCompact(example.price)}</span><b className={example.premiumPct >= 0 ? "is-positive" : "is-negative"}>{formatSignedPercent(example.premiumPct)}</b></div>
            </div>)}
          </div> : null}
          <p className="league-price-popover__note">Rein historisch: bezahlter Kaufpreis relativ zum gespeicherten Marktwert am bzw. vor dem Transfertag. Kein Fair-Value-Score.</p>
        </>}
      </div>,
      document.body,
    ) : null}
  </>;
}

function Metric({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>;
}
