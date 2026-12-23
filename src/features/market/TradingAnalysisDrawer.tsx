import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Clock3, X } from "lucide-react";
import { SegmentedFilter, type FilterOption } from "@/components/ui/SegmentedFilter";
import { SideDrawer } from "@/components/ui/SideDrawer";
import { errorMessage } from "@/lib/error-message";
import { formatSignedCurrency, formatShortDate, formatSignedPercent, toneOf, type Tone } from "@/lib/format";
import { getBundledTeamLogo } from "@/lib/team-assets";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import { getTradingAnalysis, type TradeCycle } from "./trading-api";
import "./trading.css";

type TradeFilter = "ALL" | "CLOSED" | "OPEN";

const FILTERS: FilterOption<TradeFilter>[] = [
  { value: "ALL", label: "Alle" },
  { value: "CLOSED", label: "Abgeschlossen" },
  { value: "OPEN", label: "Offen" },
];

export function TradingAnalysisDrawer({ leagueId, onClose }: { leagueId: string; onClose: () => void }) {
  const { openPlayerDetail } = usePlayerDetail();
  const [filter, setFilter] = useState<TradeFilter>("ALL");
  const query = useQuery({ queryKey: ["trading-analysis", leagueId], queryFn: () => getTradingAnalysis(leagueId), staleTime: 60_000 });

  const trades = useMemo(() => (query.data?.trades ?? []).filter((trade) => {
    if (filter === "OPEN") return trade.cycleType === "OPEN_TRADE";
    if (filter === "CLOSED") return trade.cycleType === "CLOSED_TRADE" || trade.cycleType === "CLOSED_START_SQUAD_TRADE";
    return true;
  }), [filter, query.data]);

  return <SideDrawer label="Handelsbilanz" className="trading-drawer" onClose={onClose}>
      <header className="trading-header">
        <div><span className="trading-eyebrow">HISTORIE</span><h2>HANDELSBILANZ</h2><p>Gewinn und Verlust deiner Käufe und Verkäufe und ob du zum richtigen Zeitpunkt verkauft hast.</p></div>
        <button type="button" className="trading-close" onClick={onClose} aria-label="Handelsbilanz schließen"><X size={19}/></button>
      </header>

      {query.isLoading ? <div className="trading-state">Transferhistorie wird ausgewertet …</div> : query.isError ? <div className="trading-state is-error">{errorMessage(query.error, "Die Handelsbilanz konnte nicht geladen werden.")}</div> : query.data ? <>
        <div className="trading-summary">
          <Metric label="Gewinn / Verlust" value={formatSignedCurrency(query.data.summary.realizedPnl)} tone={toneOf(query.data.summary.realizedPnl)} />
          <Metric label="Ø Rendite" value={formatSignedPercent(query.data.summary.averageRoiPct)} tone={toneOf(query.data.summary.averageRoiPct)} />
          <Metric label="Verkäufe" value={`${query.data.summary.closedTrades}`} sub={`${query.data.summary.openTrades} offen`} />
          <Metric label="Verkaufszeitpunkt" value={`${query.data.summary.goodExits} gut`} sub={`${query.data.summary.earlyExits} zu früh`} />
        </div>

        <div className="trading-filters">
          <SegmentedFilter label="Nach Abschluss filtern" options={FILTERS} value={filter} onChange={setFilter} />
        </div>

        <div className="trading-list">
          {trades.map((trade) => {
            const logo = getBundledTeamLogo(trade.teamId);
            return <button type="button" className="trade-row" key={`${trade.playerId}-${trade.sortDate}-${trade.cycleType}`} onClick={() => openPlayerDetail({ playerId: trade.playerId, leagueId, context: { source: "market", label: "Handelsbilanz" } })}>
              <div className="trade-player">{logo ? <img src={logo} alt="" aria-hidden/> : null}<div><strong>{trade.playerName}</strong><span>{cycleLabel(trade)} · {tradeDate(trade)}</span></div></div>
              <div className="trade-money"><span>{trade.cycleType === "OPEN_TRADE" ? "Aktuell" : "Ergebnis"}</span><strong className={`is-${toneOf(trade.pnl)}`}>{formatSignedCurrency(trade.pnl)}</strong>{trade.roiPct != null ? <small>{formatSignedPercent(trade.roiPct)} Rendite</small> : null}</div>
              <div className="trade-holding"><Clock3 size={13}/><span>{trade.holdingDays == null ? "—" : `${trade.holdingDays} T`}</span></div>
              <div className="trade-verdict"><strong>{trade.verdict}</strong>{trade.sellDate ? <span>{trade.exitVerdict}{postLabel(trade)}</span> : null}</div>
            </button>;
          })}
          {!trades.length ? <div className="trading-state">Für diesen Filter gibt es keine Einträge.</div> : null}
        </div>
      </> : null}
    </SideDrawer>;
}

function Metric({ label, value, sub, tone: valueTone = "neutral" }: { label: string; value: string; sub?: string; tone?: Tone }) { return <div className="trading-metric"><span>{label}</span><strong className={`is-${valueTone}`}>{value}</strong>{sub ? <small>{sub}</small> : null}</div>; }
function cycleLabel(trade: TradeCycle) { if (trade.cycleType === "OPEN_TRADE") return "Noch im Kader"; if (trade.cycleType === "CLOSED_START_SQUAD_TRADE") return "Startbestand · Kaufpreis geschätzt"; if (trade.cycleType === "UNPAIRED_SALE") return "Verkauf · Kaufpreis unbekannt"; return "Gekauft und verkauft"; }
function postLabel(trade: TradeCycle) { const value = trade.post7dPct ?? trade.post3dPct; return value == null ? "" : ` · ${trade.post7dPct != null ? "+7T" : "+3T"} ${formatSignedPercent(value)}`; }
function tradeDate(trade: TradeCycle) { const date = trade.sellDate ?? trade.buyDate; return date ? formatShortDate(date) : "Datum unbekannt"; }
