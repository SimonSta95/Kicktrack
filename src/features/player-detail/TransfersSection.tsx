import { dateOnlyToUtcMs } from "@/lib/date-only";
import { formatCurrency, formatShortDate, formatSignedCompactCurrency, formatSignedPercent, toneOf } from "@/lib/format";
import { ArrowRight } from "lucide-react";
import { buildTransferChain } from "./transfer-chain";
import type { MarketValuePoint, PlayerTransfer } from "./types";

export function TransfersSection({ transfers, available, marketValues }: { transfers: PlayerTransfer[]; available: boolean; marketValues: MarketValuePoint[] }) {
  return (
    <section className="player-section player-transfers">
      <div className="player-section__heading">
        <div><span>Transfers in der Liga</span><strong>{transfers.length ? `${transfers.length} erfasst` : "Keine erfasst"}</strong></div>
        <small>Abgeschlossene Kickbase-Transfers</small>
      </div>
      {transfers.length ? (
        <div className="player-transfers__list">
          {buildTransferChain(transfers).map((transfer, index) => {
            const date = transfer.date.slice(0, 10);
            const marketValuePoint = marketValueOnOrBefore(marketValues, date);
            const marketValue = marketValuePoint?.value ?? null;
            const premium = marketValue == null ? null : transfer.price - marketValue;
            const premiumPct = marketValue != null && marketValue > 0 && premium != null ? premium / marketValue * 100 : null;
            return (
              <article className="player-transfer" key={`${transfer.managerId ?? "kickbase"}-${transfer.date}-${transfer.price}-${index}`}>
                <span className="player-transfer__avatar">{transfer.to.slice(0, 1).toUpperCase()}</span>
                <div className="player-transfer__owner">
                  <div>
                    <span title={transfer.from ?? "Der Vorbesitzer geht aus der Transferhistorie nicht hervor."}>{transfer.from ?? "Unbekannt"}</span>
                    <ArrowRight size={13} role="img" aria-label="an" />
                    <strong title={transfer.to}>{transfer.to}</strong>
                  </div>
                  <small>{formatShortDate(date)}</small>
                </div>
                <div className="player-transfer__price">
                  <strong>{formatCurrency(transfer.price)}</strong>
                  {premium != null && premiumPct != null ? <small className={`tone-${toneOf(premium)}`}>{formatSignedCompactCurrency(premium)} · {formatSignedPercent(premiumPct)} zum MW</small> : <small>MW am Transfertag nicht verfügbar</small>}
                </div>
              </article>
            );
          })}
        </div>
      ) : available ? (
        <div className="player-section__empty">Kickbase liefert für diesen Spieler in der aktiven Liga keine abgeschlossenen Transfers.</div>
      ) : (
        <div className="player-section__empty">Die Transferhistorie konnte gerade nicht geladen werden. Die übrigen Spielerdaten bleiben verfügbar.</div>
      )}
    </section>
  );
}

function marketValueOnOrBefore(points: MarketValuePoint[], date: string) {
  let result: MarketValuePoint | null = null;
  for (const point of points) {
    if (point.date > date) break;
    if (point.date <= date && point.value > 0) result = point;
  }
  if (!result) return null;
  const ageMs = dateOnlyToUtcMs(date) - dateOnlyToUtcMs(result.date);
  return ageMs >= 0 && ageMs <= 2 * 86_400_000 ? result : null;
}
