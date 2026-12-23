import { useMemo } from "react";
import { MarketDynamicsIndicator } from "@/components/market-dynamics/MarketDynamicsIndicator";
import { MvPredictionIndicator } from "@/components/mv-prediction/MvPredictionIndicator";
import { formatNumber, formatSignedCompactCurrency, toneOf } from "@/lib/format";
import { analyzeMarketDynamics, analyzePoints } from "../analytics/player-analytics";
import { useMvPredictions } from "../analytics/use-mv-predictions";
import type { MarketValuePoint, PlayerPerformanceEntry } from "./types";

export function AnalyticsOverview({ leagueId, playerId, marketValues, performance, marketValue, currentDelta }: { leagueId: string; playerId: string; marketValues: MarketValuePoint[]; performance: PlayerPerformanceEntry[]; marketValue: number | null; currentDelta: number | null }) {
  const dynamics = useMemo(() => analyzeMarketDynamics(marketValues, marketValue, currentDelta), [marketValues, marketValue, currentDelta]);
  const points = useMemo(() => analyzePoints(performance), [performance]);
  const predictionInputs = useMemo(() => [{ playerId, marketValue, marketValueChange24h: currentDelta }], [playerId, marketValue, currentDelta]);
  const predictionQuery = useMvPredictions(leagueId, predictionInputs);
  const prediction = predictionQuery.byPlayer.get(playerId);
  return (
    <section className="player-section analytics-overview">
      <div className="player-section__heading"><div><span>Analyse</span><strong>Marktwert und Form</strong></div><small>Aus gespeicherten Kickbase-Daten</small></div>
      <div className="analytics-overview__grid">
        <div className="analytics-card">
          <span className="analytics-card__label">MW-Dynamik</span>
          <strong className={`analytics-dynamics tone-${dynamics.tone}`}><MarketDynamicsIndicator dynamics={dynamics} detail /></strong>
          <p>{dynamics.reason}</p>
          {dynamics.recentSteps.length ? <div className="analytics-steps">{dynamics.recentSteps.slice(-4).map((step, index) => <span className={`tone-${toneOf(step)}`} key={`${step}-${index}`}>{formatSignedCompactCurrency(step)}</span>)}</div> : null}
        </div>
        <div className="analytics-card">
          <span className="analytics-card__label">Punkteform</span>
          <strong className={`analytics-dynamics ${points.form === "UP" ? "tone-positive" : points.form === "DOWN" ? "tone-negative" : ""}`}>{points.formLabel}</strong>
          <p>{points.sampleSize ? `${points.sampleSize} aktive Spieltage · ${points.volatilityLabel}` : "Noch keine Spiele in dieser Saison."}</p>
          <div className="analytics-steps"><span>Letzte 3: {formatNumber(points.rolling3, 1)}</span><span>Letzte 5: {formatNumber(points.rolling5, 1)}</span></div>
        </div>
        <div className="analytics-card analytics-card--prediction">
          <span className="analytics-card__label">Prognose · 22 Uhr</span>
          {prediction ? <MvPredictionIndicator prediction={prediction} quality={predictionQuery.data?.quality} detail /> : <strong className="analytics-dynamics">Noch keine Prognose</strong>}
        </div>
      </div>
    </section>
  );
}

export function PointsAnalysisSection({ entries }: { entries: PlayerPerformanceEntry[] }) {
  const analysis = useMemo(() => analyzePoints(entries), [entries]);
  if (!analysis.sampleSize) return null;
  return (
    <section className="player-section">
      <div className="player-section__heading"><div><span>Punkteanalyse</span><strong>{analysis.sampleSize} Spieltage</strong></div><small>Aktuelle Saison</small></div>
      <div className="points-analysis-grid">
        <AnalysisMetric label="Saison Ø" value={formatNumber(analysis.seasonAverage, 1)} />
        <AnalysisMetric label="Letzte 3" value={formatNumber(analysis.rolling3, 1)} />
        <AnalysisMetric label="Letzte 5" value={formatNumber(analysis.rolling5, 1)} />
        <AnalysisMetric label={analysis.sampleSize >= 8 ? "Mittlerer Wert" : "Mittlerer Wert · vorläufig"} value={formatNumber(analysis.median, 1)} />
        <AnalysisMetric label="Schwacher Tag" value={formatNumber(analysis.floor, 1)} />
        <AnalysisMetric label="Starker Tag" value={formatNumber(analysis.ceiling, 1)} />
        <AnalysisMetric label="Ø Minuten" value={analysis.minutesAverage == null ? "—" : `${formatNumber(analysis.minutesAverage, 0)}'`} />
        <AnalysisMetric label="Schwankung" value={analysis.volatilityLabel} text />
      </div>
    </section>
  );
}

function AnalysisMetric({ label, value, text = false }: { label: string; value: string; text?: boolean }) {
  return <div className={`analysis-metric ${text ? "is-text" : ""}`}><span>{label}</span><strong>{value}</strong></div>;
}
