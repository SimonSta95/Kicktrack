import { useMemo, useState } from "react";
import { EuroInput } from "@/components/ui/EuroInput";
import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageHeader } from "@/components/ui/PageHeader";
import { PageState } from "@/components/ui/PageState";
import { SegmentedFilter } from "@/components/ui/SegmentedFilter";
import { ArrowRightLeft, Calculator, CircleAlert, RefreshCw, ShieldCheck, Sparkles, UsersRound } from "lucide-react";
import { useRecentForms } from "@/features/analytics/use-player-histories";
import { useNextMatchday } from "@/features/squad/use-next-matchday";
import type { PlayerPosition } from "@/features/squad/types";
import { useAccountQuery, useMarketQuery, useSquadQuery } from "@/hooks/use-league-data";
import { formatEuroInput, parseEuroInput } from "@/lib/euro-input";
import { formatCurrency, formatPoints, formatSignedPoints } from "@/lib/format";
import { DEFAULT_SQUAD_LIMIT } from "@/lib/kickbase-rules";
import {
  FORMATIONS,
  lineupPoints,
  marketPlanningPlayer,
  bestLineup,
  projectPlayer,
  simulateTransfer,
  squadPlanningPlayer,
  type ExpectedPlayer,
  type Venue,
} from "./planning-model";
import "./planning.css";

const POSITION_LABEL: Record<PlayerPosition, string> = {
  GOALKEEPER: "Tor",
  DEFENDER: "Abwehr",
  MIDFIELDER: "Mittelfeld",
  FORWARD: "Sturm",
  UNKNOWN: "Unbekannt",
};

const VENUE_LABEL: Record<Venue, string> = {
  home: "Heimspiel",
  away: "Auswärts",
  none: "Kein Spiel",
  unknown: "Spielplan fehlt",
};

export function PlannerPage({ leagueId }: { leagueId: string }) {
  const [formationId, setFormationId] = useState("4-4-2");
  // null = follow the best lineup; an array holds the manual selection.
  const [manualIds, setManualIds] = useState<string[] | null>(null);
  const [marketPlayerId, setMarketPlayerId] = useState("");
  const [price, setPrice] = useState("");
  const formation = FORMATIONS.find((item) => item.id === formationId) ?? FORMATIONS[3];
  const squadQuery = useSquadQuery(leagueId, { staleTime: 60_000 });
  const marketQuery = useMarketQuery(leagueId, { staleTime: 60_000 });
  const accountQuery = useAccountQuery(leagueId, { staleTime: 30_000 });
  const fixturesQuery = useNextMatchday(leagueId);
  const allIds = useMemo(() => [
    ...(squadQuery.data?.players.map((player) => player.id) ?? []),
    ...(marketQuery.data?.entries.map((player) => player.playerId) ?? []),
  ], [marketQuery.data?.entries, squadQuery.data?.players]);
  const formsQuery = useRecentForms(leagueId, allIds);

  const squad = useMemo(() => (squadQuery.data?.players ?? []).map((player) => projectPlayer(
    squadPlanningPlayer(player), formsQuery.data?.forms[player.id], fixturesQuery.data?.fixtures ?? [],
  )), [fixturesQuery.data?.fixtures, formsQuery.data?.forms, squadQuery.data?.players]);
  // Own listings also appear on the market but cannot be bought.
  const market = useMemo(() => {
    const ownIds = new Set(squad.map((player) => player.id));
    return (marketQuery.data?.entries ?? [])
      .filter((entry) => entry.position !== "UNKNOWN" && !ownIds.has(entry.playerId))
      .map((entry) => projectPlayer(marketPlanningPlayer(entry), formsQuery.data?.forms[entry.playerId], fixturesQuery.data?.fixtures ?? []))
      .sort((a, b) => b.expectedPoints - a.expectedPoints);
  }, [fixturesQuery.data?.fixtures, formsQuery.data?.forms, marketQuery.data?.entries, squad]);
  const selectedIds = useMemo(
    () => manualIds ?? bestLineup(squad, formation).map((player) => player.id),
    [formation, manualIds, squad],
  );

  const selected = useMemo(() => selectedIds.flatMap((id) => {
    const player = squad.find((candidate) => candidate.id === id);
    return player ? [player] : [];
  }), [selectedIds, squad]);
  const purchase = market.find((player) => player.id === marketPlayerId) ?? null;
  const numericPrice = parseEuroInput(price);
  const budget = accountQuery.data?.budgetAfterActiveBids ?? accountQuery.data?.budget ?? 0;
  const simulation = useMemo(() => purchase && numericPrice ? simulateTransfer(
    squad, purchase, numericPrice, budget, formation, accountQuery.data?.squadLimit ?? DEFAULT_SQUAD_LIMIT,
  ) : null, [accountQuery.data?.squadLimit, budget, formation, numericPrice, purchase, squad]);

  function selectMarketPlayer(id: string) {
    const player = market.find((candidate) => candidate.id === id);
    const listing = marketQuery.data?.entries.find((candidate) => candidate.playerId === id);
    setMarketPlayerId(id);
    setPrice(formatEuroInput(listing?.price ?? player?.marketValue));
  }

  function togglePlayer(player: ExpectedPlayer) {
    // Players that have left the squad since the selection drop out here.
    const currentIds = selected.map((candidate) => candidate.id);
    if (currentIds.includes(player.id)) {
      setManualIds(currentIds.filter((id) => id !== player.id));
      return;
    }
    const samePosition = selected.filter((candidate) => candidate.position === player.position);
    if (samePosition.length < formation[player.position]) {
      setManualIds([...currentIds, player.id]);
      return;
    }
    const weakest = [...samePosition].sort((a, b) => a.expectedPoints - b.expectedPoints)[0];
    if (weakest) setManualIds(currentIds.map((id) => id === weakest.id ? player.id : id));
  }

  function selectFormation(id: string) {
    setFormationId(id);
    setManualIds(null);
  }

  if (squadQuery.isLoading || marketQuery.isLoading || accountQuery.isLoading) return <PageState kind="loading" title="Planungsdaten werden geladen …" />;
  if (squadQuery.isError || marketQuery.isError || accountQuery.isError) {
    const retry = () => { for (const query of [squadQuery, marketQuery, accountQuery]) if (query.isError) void query.refetch(); };
    return <PageState kind="error" title="Planungsdaten konnten nicht vollständig geladen werden." retry={retry} />;
  }

  return (
    <section className="planner-page">
      <PageHeader title="Aufstellung & Transfers" subtitle="Plane deine beste Elf und prüfe, ob ein Marktspieler deinen Kader wirklich verbessert.">
        <div className="planner-model-note"><Sparkles size={16}/><div><strong>So entstehen die erwarteten Punkte</strong><span>Ø Punkte · letzte Form · Einsatzstatus · Heim/Auswärts</span></div></div>
      </PageHeader>

      <MetricStrip>
        <Metric label="Geplante Elf" value={`${selected.length}/11`} hint={formation.label} />
        <Metric label="Erwartete Punkte" value={formatPoints(lineupPoints(selected))} hint={`Spieltag ${fixturesQuery.data?.dayNumber ?? "–"}`} />
        <Metric label="Verfügbares Budget" value={formatCurrency(budget)} hint="nach sichtbaren Geboten" />
      </MetricStrip>

      <div className="planner-layout">
        <section className="planner-card lineup-planner">
          <header className="planner-card__header"><div><UsersRound size={17}/><span>Aufstellungsplaner</span></div><button type="button" onClick={() => setManualIds(null)}><RefreshCw size={13}/>Beste Elf</button></header>
          <div className="formation-tabs">
            <SegmentedFilter label="Formation wählen" options={FORMATIONS.map(({ id, label }) => ({ value: id, label }))} value={formation.id} onChange={selectFormation} />
          </div>
          <div className="lineup-pitch">
            {(["FORWARD", "MIDFIELDER", "DEFENDER", "GOALKEEPER"] as PlayerPosition[]).map((position) => (
              <div className={`lineup-row is-${position.toLowerCase()}`} key={position}>
                {selected.filter((player) => player.position === position).sort((a, b) => b.expectedPoints - a.expectedPoints).map((player) => <PlayerChip key={player.id} player={player} onClick={() => togglePlayer(player)} />)}
                {Array.from({ length: Math.max(formation[position] - selected.filter((player) => player.position === position).length, 0) }, (_, index) => <div className="lineup-empty" key={index}>+</div>)}
              </div>
            ))}
          </div>
          <div className="planner-bench"><div className="planner-subheading"><span>Bank & Alternativen</span><small>Klick ersetzt den schwächsten Spieler derselben Position</small></div>
            <div className="bench-list">{squad.filter((player) => !selectedIds.includes(player.id)).sort((a, b) => b.expectedPoints - a.expectedPoints).map((player) => <button type="button" key={player.id} onClick={() => togglePlayer(player)}><span>{player.firstName ? `${player.firstName} ` : ""}{player.name}</span><small>{POSITION_LABEL[player.position]} · {formatPoints(player.expectedPoints)}</small></button>)}</div>
          </div>
        </section>

        <section className="planner-card transfer-simulator">
          <header className="planner-card__header"><div><Calculator size={17}/><span>Transfer-Simulator</span></div><small>keine echte Aktion</small></header>
          <label className="sim-field"><span>Marktspieler</span><select value={marketPlayerId} onChange={(event) => selectMarketPlayer(event.target.value)}><option value="">Spieler auswählen …</option>{market.map((player) => <option value={player.id} key={player.id}>{player.name} · {formatPoints(player.expectedPoints)}</option>)}</select></label>
          <label className="sim-field"><span>Geplanter Kaufpreis</span><EuroInput value={price} onValueChange={setPrice} placeholder="0 €" aria-invalid={Boolean(price.trim()) && !numericPrice} /></label>

          {!purchase ? <div className="sim-placeholder"><ArrowRightLeft size={24}/><strong>Transfer auswählen</strong><p>KickTrack sucht danach die punkteschonendste Verkaufslösung.</p></div> : !numericPrice ? <div className="sim-placeholder is-warning" role="alert"><CircleAlert size={24}/><strong>Kaufpreis nicht lesbar</strong><p>Bitte einen ganzen Euro-Betrag eingeben, zum Beispiel 1.500.000.</p></div> : simulation ? <div className="simulation-result">
            <div className={`simulation-verdict ${simulation.pointsDelta >= 0 ? "is-positive" : "is-negative"}`}><span>Effekt auf deine beste Elf</span><strong>{formatSignedPoints(simulation.pointsDelta)}</strong><small>{formatPoints(simulation.baselinePoints)} → {formatPoints(simulation.projectedPoints)}</small></div>
            <div className="simulation-lines">
              <ResultLine label="Kauf" value={`${purchase.name} · ${formatCurrency(simulation.price)}`} />
              <ResultLine label="Verkaufen" value={simulation.sales.length ? simulation.sales.map((player) => player.name).join(", ") : "Niemanden"} />
              <ResultLine label="Geschätzter Erlös" value={formatCurrency(simulation.saleProceeds)} />
              <ResultLine label="Restbudget" value={formatCurrency(simulation.remainingBudget)} />
            </div>
            <div className="simulation-note"><ShieldCheck size={14}/><span>Verkaufserlöse werden mit dem aktuellen Marktwert geschätzt. Tatsächliche Kickbase-Angebote können darunter oder darüber liegen.</span></div>
          </div> : <div className="sim-placeholder is-warning"><CircleAlert size={24}/><strong>Kein gültiges Szenario</strong><p>Budget, Kaderlimit oder Positionsbesetzung lassen sich mit höchstens drei Verkäufen nicht erfüllen.</p></div>}
        </section>
      </div>
    </section>
  );
}

function PlayerChip({ player, onClick }: { player: ExpectedPlayer; onClick: () => void }) {
  return <button type="button" className="lineup-player" onClick={onClick} title="Aus der geplanten Elf entfernen"><span>{player.name}</span><strong>{formatPoints(player.expectedPoints)}</strong><small>{player.availabilityFactor < 1 ? "Status-Risiko" : VENUE_LABEL[player.venue]}</small></button>;
}

function ResultLine({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>;
}
