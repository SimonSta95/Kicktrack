import { useMemo, useState } from "react";
import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageHeader } from "@/components/ui/PageHeader";
import { PageState } from "@/components/ui/PageState";
import { SegmentedFilter } from "@/components/ui/SegmentedFilter";
import { AlertTriangle, BadgeEuro, CircleDot, Store, UsersRound } from "lucide-react";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import { useElementSize } from "@/hooks/use-element-size";
import { useSquadQuery } from "@/hooks/use-league-data";
import { formatCompactCurrency, formatNumber, formatSignedPercent } from "@/lib/format";
import { fullPlayerName } from "@/lib/player-name";
import { useFairValueModel } from "./use-fair-value-model";
import { filterFairValuePlayers, type FairValueScope } from "./filter-fair-value";
import type { FairValueCurvePoint, FairValueRating, RatedFairValuePlayer } from "./types";
import "./fair-value.css";

const POSITIONS = [
  { value: 0, label: "Alle" },
  { value: 1, label: "TW" },
  { value: 2, label: "ABW" },
  { value: 3, label: "MF" },
  { value: 4, label: "ST" },
] as const;

const SCOPES: Array<{ value: FairValueScope; label: string }> = [
  { value: "all", label: "Alle" },
  { value: "market", label: "Auf dem Markt" },
  { value: "mine", label: "Mein Kader" },
];

type RatingFilter = "all" | FairValueRating;

const RATINGS = (["all", "cheap", "fair", "expensive"] as const).map((value) => ({ value, label: ratingLabel(value) }));

export function FairValuePage({ leagueId }: { leagueId: string }) {
  const { openPlayerDetail } = usePlayerDetail();
  const [position, setPosition] = useState<(typeof POSITIONS)[number]["value"]>(3);
  const [scope, setScope] = useState<FairValueScope>("all");
  const [rating, setRating] = useState<RatingFilter>("all");
  const [fitOnly, setFitOnly] = useState(true);
  const { query, model } = useFairValueModel(leagueId);
  const squadQuery = useSquadQuery(leagueId, { enabled: scope === "mine" && model !== null });
  const ownPlayerIds = useMemo(
    () => new Set(squadQuery.data?.players.map((player) => player.id)),
    [squadQuery.data],
  );
  const filtered = useMemo(() => filterFairValuePlayers(model?.players ?? [], {
    scope, position, fitOnly, rating, ownPlayerIds,
  }), [model, scope, position, fitOnly, rating, ownPlayerIds]);
  const squadPending = scope === "mine" && squadQuery.isPending;
  const squadFailed = scope === "mine" && squadQuery.isError;

  if (query.isLoading) return <PageState kind="loading" title="Fair-Value-Daten werden aus den Liga-Kadern geladen …" />;
  if (query.isError) return <PageState kind="error" title="Die Fair-Value-Daten konnten nicht geladen werden." retry={() => query.refetch()} />;

  return (
    <section className="fair-value-page">
      <PageHeader title="Fair Value" subtitle="Was Stammspieler mit vergleichbaren Punkten auf ihrer Position in deiner Liga kosten.">
        <div className="fair-value-source"><UsersRound size={15}/><span>{query.data?.loadedManagerCount ?? 0}/{query.data?.managerCount ?? 0} Managerkader</span></div>
      </PageHeader>

      {model ? (
        <>
          <MetricStrip>
            <Metric label="Bewertet" value={String(model.players.length)} hint={`ab ${model.minGames} geschätzten Einsätzen`} icon={<CircleDot />} />
            <Metric label="Günstig" value={String(model.players.filter((player) => player.rating === "cheap").length)} hint="mindestens 25 % unter Fair Value" tone="cheap" />
            <Metric label="Teuer" value={String(model.players.filter((player) => player.rating === "expensive").length)} hint="mindestens 25 % über Fair Value" tone="expensive" />
            <Metric label="Typische Abweichung" value={`± ${formatNumber(model.typicalGap * 100, 1)} %`} hint="kleinere Abstände sind wenig belastbar" icon={<BadgeEuro />} />
          </MetricStrip>

          <div className="fair-value-filters">
            <SegmentedFilter label="Position" options={POSITIONS} value={position} onChange={setPosition} />
            <SegmentedFilter label="Auswahl" options={SCOPES} value={scope} onChange={setScope} />
            <button type="button" className="filter-toggle" aria-pressed={fitOnly} onClick={() => setFitOnly((value) => !value)}>Nur fitte Spieler</button>
          </div>

          {(query.data?.unavailableManagerCount ?? 0) > 0 ? <div className="fair-value-warning"><AlertTriangle size={14}/> {query.data!.unavailableManagerCount} Managerkader konnten nicht geladen werden; Kurve und Stichprobe sind entsprechend unvollständig.</div> : null}

          <section className="fair-value-chart-card">
            <header><div><span>Marktwert und Punkte</span>{!squadPending && !squadFailed && <strong>{filtered.length} Spieler in der Auswahl</strong>}</div><p>{position ? "Die Linie zeigt den Fair Value der Position; die Marktwert-Achse ist logarithmisch." : "Wähle eine Position, um ihre Fair-Value-Kurve und das ±25-%-Band zu sehen."}</p></header>
            {squadPending ? (
              <PageState kind="loading" title="Dein Kader wird geladen …" />
            ) : squadFailed ? (
              <PageState kind="error" title="Dein Kader konnte nicht geladen werden." retry={() => squadQuery.refetch()} />
            ) : filtered.length ? (
              <FairValueChart
                players={filtered}
                curve={position ? model.curves[position] : undefined}
                band={model.band}
                onPick={(playerId) => openPlayerDetail({ playerId, leagueId, context: { source: "other", label: "Fair Value" } })}
              />
            ) : <div className="fair-value-empty">{scope === "mine"
              ? `Kein bewerteter Spieler aus deinem Kader passt zur Auswahl. Für die Bewertung sind mindestens ${model.minGames} geschätzte Einsätze nötig.`
              : "Keine Spieler passen zu dieser Auswahl."}</div>}
            <div className="fair-value-legend"><span><i className="is-cheap"/> Günstig</span><span><i className="is-fair"/> Fair</span><span><i className="is-expensive"/> Teuer</span>{position ? <><span><b/> Fair Value</span><span><b className="is-dashed"/> ± 25 %</span></> : null}</div>
          </section>

          <div className="fair-value-rating-filter">
            <SegmentedFilter label="Nach Bewertung filtern" options={RATINGS} value={rating} onChange={setRating} />
            <span>Modellbasis: {model.sourceCount} Spieler aus Managerkadern und Transfermarkt.</span>
          </div>
        </>
      ) : (
        <div className="fair-value-insufficient"><AlertTriangle size={20}/><strong>Noch keine belastbare Kurve</strong><p>Für das Modell werden mindestens 30 Spieler mit Marktwert, Ø Punkten und ausreichend belegten Einsätzen benötigt.</p></div>
      )}
    </section>
  );
}

function FairValueChart({ players, curve, band, onPick }: { players: RatedFairValuePlayer[]; curve?: FairValueCurvePoint[]; band: number; onPick: (playerId: string) => void }) {
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  // Drawn in real pixels, so the chart fills the card and the tooltip sits at its dot.
  const { ref, width, height } = useElementSize<HTMLDivElement>();
  const left = 88, right = 22, top = 20, bottom = 48;
  const allValues = [...players.map((player) => player.marketValue), ...(curve ?? []).flatMap((point) => [point.value * (1 - band), point.value * (1 + band)])].filter((value) => value > 0);
  const minValue = Math.max(250_000, Math.min(...allValues));
  const maxValue = Math.max(minValue * 2, Math.max(...allValues));
  const maxPoints = Math.max(50, ...players.map((player) => player.averagePoints), ...(curve ?? []).map((point) => point.points));
  const xMax = Math.ceil(maxPoints / 50) * 50;
  const x = (value: number) => left + value / xMax * (width - left - right);
  const logMin = Math.log(minValue), logMax = Math.log(maxValue);
  const y = (value: number) => top + (1 - (Math.log(Math.max(value, minValue)) - logMin) / Math.max(logMax - logMin, 0.0001)) * (height - top - bottom);
  const xTicks = Array.from({ length: xMax / 50 + 1 }, (_, index) => index * 50);
  const yTicks = [250_000, 500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000, 20_000_000, 50_000_000, 100_000_000, 200_000_000].filter((value) => value >= minValue && value <= maxValue);
  const hovered = players.find((player) => player.playerId === hoveredId) ?? null;
  const path = (points: FairValueCurvePoint[], factor = 1) => points.map((point, index) => `${index ? "L" : "M"}${x(point.points).toFixed(1)},${y(point.value * factor).toFixed(1)}`).join(" ");

  return (
    <div className="fair-value-chart" ref={ref}>
      {width > 0 ? <svg width={width} height={height} role="img" aria-label="Marktwert im Verhältnis zu durchschnittlichen Punkten">
        {yTicks.map((tick) => <g key={tick}><line x1={left} x2={width - right} y1={y(tick)} y2={y(tick)} className="fair-grid"/><text x={left - 10} y={y(tick) + 4} textAnchor="end" className="fair-axis-label">{formatCompactCurrency(tick)}</text></g>)}
        {xTicks.map((tick) => <g key={tick}><line x1={x(tick)} x2={x(tick)} y1={top} y2={height - bottom} className="fair-grid"/><text x={x(tick)} y={height - 20} textAnchor="middle" className="fair-axis-label">{tick}</text></g>)}
        {curve ? <><path d={path(curve, 1 + band)} className="fair-curve-band"/><path d={path(curve, 1 - band)} className="fair-curve-band"/><path d={path(curve)} className="fair-curve"/></> : null}
        {players.map((player) => {
          const cx = x(player.averagePoints), cy = y(player.marketValue);
          const className = `fair-dot is-${player.rating}`;
          return <g key={player.playerId} className="fair-dot-target" tabIndex={0} role="button" aria-label={`${fullPlayerName(player.name, player.firstName)}, Fair-Value-Details öffnen`} onMouseEnter={() => setHoveredId(player.playerId)} onMouseLeave={() => setHoveredId(null)} onFocus={() => setHoveredId(player.playerId)} onBlur={() => setHoveredId(null)} onClick={() => onPick(player.playerId)} onKeyDown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); onPick(player.playerId); } }}><circle cx={cx} cy={cy} r="12" fill="transparent"/>{player.rating === "expensive" ? <path d={`M${cx},${cy - 6} L${cx + 6},${cy} L${cx},${cy + 6} L${cx - 6},${cy} Z`} className={className}/> : <circle cx={cx} cy={cy} r={player.rating === "cheap" ? 5 : 3.5} className={className}/>}</g>;
        })}
        <text x={(left + width - right) / 2} y={height - 2} textAnchor="middle" className="fair-axis-title">Ø Punkte</text>
      </svg> : null}
      {hovered ? <FairTooltip player={hovered} left={x(hovered.averagePoints)} top={y(hovered.marketValue)} flip={x(hovered.averagePoints) > width * 0.72}/> : null}
    </div>
  );
}

function FairTooltip({ player, left, top, flip }: { player: RatedFairValuePlayer; left: number; top: number; flip: boolean }) {
  return <div className={`fair-tooltip${flip ? " is-left" : ""}`} style={{ left, top }}><strong>{fullPlayerName(player.name, player.firstName)}</strong><span>Ø Punkte <b>{formatNumber(player.averagePoints, 1)}</b></span><span>Marktwert <b>{formatCompactCurrency(player.marketValue)}</b></span><span>Fair Value <b>{formatCompactCurrency(player.fairValue)}</b></span><span>{ratingLabel(player.rating)} <b className={`is-${player.rating}`}>{formatSignedPercent(player.gap * 100)}</b></span>{player.ownerName ? <small>{player.ownerName}{player.onMarket ? " · auf dem Markt" : ""}</small> : player.onMarket ? <small><Store size={10}/> Kickbase-Markt</small> : null}</div>;
}

function ratingLabel(value: RatingFilter) { return value === "all" ? "Alle" : value === "cheap" ? "Günstig" : value === "expensive" ? "Teuer" : "Fair"; }
