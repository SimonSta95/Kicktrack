import { useEffect, useMemo, useState } from "react";
import { CalendarRange } from "lucide-react";
import { SegmentedFilter } from "@/components/ui/SegmentedFilter";
import { dateOnlyToUtcMs, isDateOlderThan, recentDateCutoffMs } from "@/lib/date-only";
import { formatCurrency, formatNumber, formatShortDate, formatSignedCompactCurrency, formatSignedPercent, toneOf } from "@/lib/format";
import { MarketValueChart } from "./MarketValueChart";
import { analyzeMarketValues, type MarketValueAnalysis, type MarketValueChange } from "./market-value-analysis";
import type { MarketValuePoint } from "./types";

const RANGE_PRESETS = [
  { value: "7T", label: "7 T", days: 7 },
  { value: "30T", label: "30 T", days: 30 },
  { value: "90T", label: "90 T", days: 90 },
  { value: "1J", label: "1 J", days: 365 },
  { value: "Gesamt", label: "Gesamt", days: null },
] as const;

export function MarketValueSection({ points }: { points: MarketValuePoint[] }) {
  const [preset, setPreset] = useState<(typeof RANGE_PRESETS)[number]["value"]>("90T");
  const presetPoints = useMemo(() => filterPreset(points, preset), [points, preset]);
  const [start, setStart] = useState(0);
  const [end, setEnd] = useState(Math.max(presetPoints.length - 1, 0));

  useEffect(() => {
    setStart(0);
    setEnd(Math.max(presetPoints.length - 1, 0));
  }, [presetPoints, preset]);

  const visible = presetPoints.slice(Math.min(start, end), Math.max(start, end) + 1);
  const analysis = useMemo(() => analyzeMarketValues(visible), [visible]);
  const delta = analysis?.totalChange ?? 0;

  return (
    <section className="player-section player-market-history">
      <div className="player-section__heading">
        <div>
          <span>Marktwertverlauf</span>
          <strong className={`tone-${toneOf(delta)}`}>
            {analysis && analysis.changes.length ? `${formatSignedCompactCurrency(delta)} · ${formatSignedPercent(analysis.totalChangePct)}` : "—"}
          </strong>
        </div>
        <SegmentedFilter label="Zeitraum wählen" options={RANGE_PRESETS} value={preset} onChange={setPreset} />
      </div>
      <div className="mv-history-freshness">{points.length ? `Letzter gespeicherter MW: ${formatShortDate(points[points.length - 1].date)}${isDateOlderThan(points[points.length - 1].date, 2) ? " · Historie möglicherweise veraltet" : ""}` : "Keine Marktwerthistorie verfügbar"}</div>
      {analysis && analysis.changes.length ? (
        <>
          <div className="mv-analysis-layout">
            <div className="mv-analysis-main">
              <MarketValueChart points={analysis.points} />
              <DailyChangeBars changes={analysis.changes} />
            </div>
            <MarketValueStatistics analysis={analysis} />
          </div>
          <RecentMarketValues changes={analysis.changes} />
        </>
      ) : <div className="player-section__empty">Für diesen Zeitraum liegen noch nicht genug Marktwerte vor.</div>}
      {presetPoints.length > 2 ? (
        <div className="chart-range-control">
          <CalendarRange size={14} />
          <span>{formatShortDate(presetPoints[Math.min(start, end)]?.date)}</span>
          <div className="dual-range">
            <input aria-label="Start des Marktwertzeitraums" type="range" min={0} max={presetPoints.length - 1} value={Math.min(start, end)} onChange={(e) => setStart(Math.min(Number(e.target.value), Math.max(start, end) - 1))} />
            <input aria-label="Ende des Marktwertzeitraums" type="range" min={0} max={presetPoints.length - 1} value={Math.max(start, end)} onChange={(e) => setEnd(Math.max(Number(e.target.value), Math.min(start, end) + 1))} />
          </div>
          <span>{formatShortDate(presetPoints[Math.max(start, end)]?.date)}</span>
        </div>
      ) : null}
    </section>
  );
}

function DailyChangeBars({ changes }: { changes: MarketValueChange[] }) {
  const visible = changes.slice(-120);
  const max = Math.max(...visible.map((change) => Math.abs(change.change)), 1);
  return (
    <div className="mv-daily-changes">
      <span className="mv-daily-changes__label">Änderung zur vorherigen Messung</span>
      <div className="mv-daily-changes__bars" role="img" aria-label="Tägliche Marktwertänderungen">
        {visible.map((change) => {
          const height = Math.max(3, Math.abs(change.change) / max * 48);
          return (
            <span className="mv-daily-change" key={change.date} title={`${formatShortDate(change.date)}: ${formatSignedCompactCurrency(change.change)} (${formatSignedPercent(change.changePct)})`}>
              {change.change > 0 ? <i className="is-positive" style={{ height }} /> : null}
              <b />
              {change.change < 0 ? <i className="is-negative" style={{ height }} /> : null}
            </span>
          );
        })}
      </div>
    </div>
  );
}

function MarketValueStatistics({ analysis }: { analysis: MarketValueAnalysis }) {
  const streak = analysis.currentStreak.direction === "flat"
    ? "Keine laufende Serie"
    : `${analysis.currentStreak.count}× ${analysis.currentStreak.direction === "up" ? "steigend" : "fallend"}`;
  return (
    <aside className="mv-statistics" aria-label="Marktwertstatistik">
      <header><span>Statistik</span><strong>{analysis.points.length} Messpunkte</strong></header>
      <StatRow label="Veränderung" value={`${formatSignedCompactCurrency(analysis.totalChange)} · ${formatSignedPercent(analysis.totalChangePct)}`} toneValue={analysis.totalChange} />
      <StatRow label="Höchstwert" value={formatCurrency(analysis.high.value)} sub={formatShortDate(analysis.high.date)} />
      <StatRow label="Tiefstwert" value={formatCurrency(analysis.low.value)} sub={formatShortDate(analysis.low.date)} />
      <StatRow label="Abstand zum Hoch" value={formatSignedPercent(analysis.distanceFromHighPct)} toneValue={analysis.distanceFromHighPct} />
      <StatRow label="Durchschnitt" value={formatCurrency(Math.round(analysis.averageValue))} />
      <StatRow label="Ø je Messung" value={formatSignedCompactCurrency(Math.round(analysis.averageChange))} toneValue={analysis.averageChange} />
      <StatRow label="Steigend / fallend" value={`${analysis.upDays} / ${analysis.downDays}`} />
      <StatRow label="Aktuelle Serie" value={streak} toneValue={analysis.currentStreak.direction === "up" ? 1 : analysis.currentStreak.direction === "down" ? -1 : 0} />
      <StatRow label="Längste Serie" value={`↑ ${analysis.longestUpStreak} · ↓ ${analysis.longestDownStreak}`} />
      <StatRow label="Bester Tag" value={analysis.bestDay ? formatSignedCompactCurrency(analysis.bestDay.change) : "—"} sub={analysis.bestDay ? formatShortDate(analysis.bestDay.date) : undefined} toneValue={1} />
      <StatRow label="Schlechtester Tag" value={analysis.worstDay ? formatSignedCompactCurrency(analysis.worstDay.change) : "—"} sub={analysis.worstDay ? formatShortDate(analysis.worstDay.date) : undefined} toneValue={-1} />
      <StatRow label="Schwankung" value={`± ${formatNumber(analysis.volatilityPct, 1)} %`} sub="Standardabweichung der Änderungen" />
    </aside>
  );
}

function StatRow({ label, value, sub, toneValue }: { label: string; value: string; sub?: string; toneValue?: number }) {
  return <div className="mv-statistics__row"><span>{label}</span><div><strong className={toneValue == null ? undefined : `tone-${toneOf(toneValue)}`}>{value}</strong>{sub ? <small>{sub}</small> : null}</div></div>;
}

function RecentMarketValues({ changes }: { changes: MarketValueChange[] }) {
  const recent = changes.slice(-14).reverse();
  if (!recent.length) return null;
  return (
    <div className="mv-recent">
      <header><span>Letzte 14 Messungen</span><small>Nur tatsächlich vorhandene Tageswerte</small></header>
      <div className="mv-recent__table-wrap">
        <table>
          <thead><tr><th>Datum</th><th>Marktwert</th><th>Veränderung</th><th>Prozent</th></tr></thead>
          <tbody>{recent.map((change) => <tr key={change.date}><td>{formatShortDate(change.date)}</td><td>{formatCurrency(change.value)}</td><td className={`tone-${toneOf(change.change)}`}>{formatSignedCompactCurrency(change.change)}</td><td className={`tone-${toneOf(change.changePct)}`}>{formatSignedPercent(change.changePct)}</td></tr>)}</tbody>
        </table>
      </div>
    </div>
  );
}

function filterPreset(points: MarketValuePoint[], value: string) { const preset = RANGE_PRESETS.find((p) => p.value === value); if (!preset?.days || !points.length) return points; const cutoff = recentDateCutoffMs(preset.days); return points.filter((point) => dateOnlyToUtcMs(point.date) >= cutoff); }
