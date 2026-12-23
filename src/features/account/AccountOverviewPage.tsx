import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  Banknote,
  CalendarClock,
  Gavel,
  ShieldAlert,
  Target,
  TrendingDown,
  TrendingUp,
  UsersRound,
  WalletCards,
} from "lucide-react";
import { useNextMatchday } from "@/features/squad/use-next-matchday";
import { getPlayerStatusLabel } from "@/components/player-status/PlayerStatus";
import { useMvPredictions } from "@/features/analytics/use-mv-predictions";
import { ForceUpdateButton, lastForceRefresh } from "@/features/refresh/ForceUpdateButton";
import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageHeader } from "@/components/ui/PageHeader";
import { PredictionReportDrawer, usePredictionReport } from "@/features/analytics/PredictionReportDrawer";
import { summarizePredictions } from "@/features/analytics/prediction-report";
import { HistoricalModelButton } from "@/features/analytics/HistoricalModelButton";
import { DailyMoversPanel } from "./DailyMoversPanel";
import { nextMatchdayStart } from "./matchday-deadline";
import type { AccountUser, LeagueAccountContext } from "./types";
import { useMarketQuery, useSquadQuery } from "@/hooks/use-league-data";
import { NO_VALUE, formatBerlinDateTime, formatCompactCurrency, formatCurrency, formatDuration, formatKickoff, formatRate, formatSignedCurrency, toneOf } from "@/lib/format";
import { DEFAULT_SQUAD_LIMIT } from "@/lib/kickbase-rules";
import "./account-overview.css";

type Props = {
  user?: AccountUser | null;
  league: LeagueAccountContext;
};

const compactMoneyFormatter = new Intl.NumberFormat("de-DE", {
  style: "currency",
  currency: "EUR",
  notation: "compact",
  maximumFractionDigits: 2,
});

export function AccountOverviewPage({ league }: Props) {
  const [, rerender] = useState(0);
  const [reportOpen, setReportOpen] = useState(false);
  const now = useMinuteClock();
  const squadQuery = useSquadQuery(league.leagueId);
  const marketQuery = useMarketQuery(league.leagueId);
  const nextMatchdayQuery = useNextMatchday(league.leagueId);

  const squad = squadQuery.data?.players ?? [];
  const market = marketQuery.data?.entries ?? [];
  const squadValue = squad.reduce((sum, player) => sum + Math.max(0, player.marketValue ?? 0), 0);
  const squadDelta24h = squad.reduce((sum, player) => sum + (player.marketValueChange24h ?? 0), 0);
  const liveSquadSize = squad.length || league.squadSize || 0;
  const squadLimit = league.squadLimit ?? DEFAULT_SQUAD_LIMIT;
  const slotsFree = Math.max(0, squadLimit - liveSquadSize);

  const predictionInputs = useMemo(
    () => squad.map((player) => ({
      playerId: player.id,
      marketValue: player.marketValue,
      marketValueChange24h: player.marketValueChange24h,
    })),
    [squad],
  );
  const predictionQuery = useMvPredictions(league.leagueId, predictionInputs);
  const predictedSquadDelta = useMemo(
    () => [...predictionQuery.byPlayer.values()].reduce((sum, prediction) => sum + (prediction.delta ?? 0), 0),
    [predictionQuery.byPlayer],
  );

  const activeBids = market
    .filter((entry) => entry.ownOffer != null && entry.ownOffer > 0)
    .sort((a, b) => (a.expiresInSeconds ?? Number.MAX_SAFE_INTEGER) - (b.expiresInSeconds ?? Number.MAX_SAFE_INTEGER));

  const statusProblems = squad.filter((player) =>
    (player.status ?? 0) !== 0 || player.statusList.some((code) => code !== 0),
  );
  const movers = [...squad]
    .filter((player) => player.marketValueChange24h != null)
    .sort((a, b) => Math.abs(b.marketValueChange24h ?? 0) - Math.abs(a.marketValueChange24h ?? 0))
    .slice(0, 5);

  const nextFixtures = useMemo(() => {
    const fixtures = nextMatchdayQuery.data?.fixtures ?? [];
    return fixtures
      .map((fixture) => {
        const homePlayers = squad.filter((player) => player.teamId === fixture.homeTeamId);
        const awayPlayers = squad.filter((player) => player.teamId === fixture.awayTeamId);
        if (!homePlayers.length && !awayPlayers.length) return null;

        const ownPlayers = homePlayers.length ? homePlayers : awayPlayers;
        const isHome = homePlayers.length > 0;
        return {
          id: fixture.matchId || `${fixture.homeTeamId}-${fixture.awayTeamId}`,
          players: ownPlayers.map((player) => player.name).join(", "),
          club: isHome ? fixture.homeTeamName : fixture.awayTeamName,
          opponent: isHome ? fixture.awayTeamName : fixture.homeTeamName,
          isHome,
          kickoff: fixture.kickoff,
        };
      })
      .filter((fixture): fixture is NonNullable<typeof fixture> => fixture != null)
      .sort((a, b) => (a.kickoff ?? "").localeCompare(b.kickoff ?? ""));
  }, [nextMatchdayQuery.data?.fixtures, squad]);

  const missingForPlus = Math.max(0, -(league.budget ?? 0));
  const riskAfterBids = (league.budgetAfterActiveBids ?? 0) < 0;
  const deadlineTone =
    (league.budget ?? 0) < 0 ? "negative" :
    riskAfterBids ? "warning" :
    "positive";

  const nextStart = nextMatchdayStart(nextMatchdayQuery.data?.matchdayStarts ?? [], now);
  const reportQuery = usePredictionReport(league.leagueId);
  const forecast = summarizePredictions(reportQuery.data?.days ?? []);
  const lastRefresh = lastForceRefresh(league.leagueId);

  return (
    <div className="overview-page">
      <PageHeader title="Übersicht" subtitle="Budget, Kader und Markt deiner Liga auf einen Blick.">
        <span className="overview-refresh-time">
          {lastRefresh ? `Alles aktualisiert: ${formatBerlinDateTime(lastRefresh)}` : "Noch nie alles aktualisiert"}
        </span>
        <ForceUpdateButton leagueId={league.leagueId} onFinished={() => rerender((value) => value + 1)} />
      </PageHeader>

      <MetricStrip>
        <Metric icon={<Banknote />} label="Verfügbar" value={formatCurrency(league.budget)} tone={toneOf(league.budget)} hint="Dein Kontostand" />
        <Metric
          icon={<WalletCards />}
          label="Nach Geboten"
          value={formatCurrency(league.budgetAfterActiveBids)}
          tone={toneOf(league.budgetAfterActiveBids)}
          hint={`${activeBids.length} ${activeBids.length === 1 ? "aktives Gebot" : "aktive Gebote"}`}
        />
        <Metric icon={<UsersRound />} label="Kaderwert" value={formatCurrency(squadValue)} hint={`${liveSquadSize} von ${squadLimit} Spielern · ${slotsFree} frei`} />
        <Metric icon={<TrendingUp />} label="Kader 24 Std." value={formatSignedCurrency(squadDelta24h)} tone={toneOf(squadDelta24h)} hint="Summe aller Marktwertänderungen" />
        <Metric
          icon={<CalendarClock />}
          label="Prognose 22 Uhr"
          value={predictionQuery.isLoading ? "…" : formatSignedCurrency(predictedSquadDelta)}
          tone={toneOf(predictedSquadDelta)}
          hint="Erwartete Änderung deines Kaders"
        />
      </MetricStrip>

      <section className={`deadline-card is-${deadlineTone}`}>
        <div className="deadline-card__icon"><CalendarClock size={21} /></div>
        <div className="deadline-card__main">
          <span>{nextStart ? `Spieltag ${nextStart.dayNumber} · ${formatKickoff(nextStart.kickoff)} Uhr` : "Nächster Spieltag"}</span>
          <strong>{nextStart ? `Noch ${countdownLabel(nextStart.seconds)}` : nextMatchdayQuery.isLoading ? "Spielplan wird geladen …" : "Kein Termin bekannt"}</strong>
          <p>
            {(league.budget ?? 0) < 0
              ? `Dir fehlen noch ${formatCurrency(missingForPlus)}, um bis zum Anpfiff im Plus zu sein.`
              : riskAfterBids
                ? "Aktuell bist du im Plus, nach deinen offenen Geboten aber im Minus."
                : "Du bist im Plus. Auch deine offenen Gebote ändern daran nichts."}
          </p>
        </div>
        <div className="deadline-card__numbers">
          <span>Jetzt</span><strong className={toneClass(league.budget)}>{formatCurrency(league.budget)}</strong>
          <span>Nach Geboten</span><strong className={toneClass(league.budgetAfterActiveBids)}>{formatCurrency(league.budgetAfterActiveBids)}</strong>
        </div>
      </section>

      <div className="overview-grid">
        <OverviewPanel title="Aktive Gebote" icon={<Gavel size={16} />} badge={String(activeBids.length)}>
          {activeBids.length ? (
            <div className="overview-list">
              {activeBids.slice(0, 5).map((entry) => (
                <div key={entry.playerId} className="overview-list__row">
                  <div><strong>{entry.name}</strong><span>{remaining(entry.expiresInSeconds)}</span></div>
                  <b>{formatCurrency(entry.ownOffer)}</b>
                </div>
              ))}
            </div>
          ) : <Empty>Keine aktiven Gebote.</Empty>}
        </OverviewPanel>

        <OverviewPanel title="Ausfälle und Risiken im Kader" icon={<ShieldAlert size={16} />} badge={String(statusProblems.length)}>
          {statusProblems.length ? (
            <div className="overview-list">
              {statusProblems.slice(0, 5).map((player) => (
                <div key={player.id} className="overview-list__row">
                  <div><strong>{player.name}</strong><span>{getPlayerStatusLabel(player.status, player.statusList, player.statusText)}</span></div>
                  <b>{compactMoney(player.marketValue)}</b>
                </div>
              ))}
            </div>
          ) : <Empty>Keine Statusprobleme im Kader.</Empty>}
        </OverviewPanel>

        <OverviewPanel title="Größte Änderungen im Kader" icon={<TrendingUp size={16} />} badge="24 Std.">
          {movers.length ? (
            <div className="overview-list">
              {movers.map((player) => (
                <div key={player.id} className="overview-list__row">
                  <div>
                    <strong>{player.name}</strong>
                    <span>{compactMoney(player.marketValue)}</span>
                  </div>
                  <b className={toneClass(player.marketValueChange24h)}>
                    {(player.marketValueChange24h ?? 0) < 0 ? <TrendingDown size={13} /> : <TrendingUp size={13} />}
                    {formatSignedCurrency(player.marketValueChange24h)}
                  </b>
                </div>
              ))}
            </div>
          ) : <Empty>Noch keine Marktwertänderungen bekannt.</Empty>}
        </OverviewPanel>

        <OverviewPanel title="Prognose-Bilanz" icon={<Target size={16} />} badge="Letzte 30 Tage">
          {forecast ? (
            <div className="overview-forecast">
              <div><span>Richtung richtig</span><strong>{formatRate(forecast.hitRate)}</strong></div>
              <div><span>Ø daneben</span><strong>{formatCompactCurrency(forecast.meanError)}</strong></div>
              <button type="button" className="page-button" onClick={() => setReportOpen(true)}>Alle Ergebnisse</button>
            </div>
          ) : (
            <Empty>{reportQuery.isLoading ? "Prognosen werden ausgewertet …" : reportQuery.isError ? "Die Prognose-Bilanz konnte nicht geladen werden." : "Noch keine ausgewertete Prognose. Öffne KickTrack vor und nach 22 Uhr."}</Empty>
          )}
          <HistoricalModelButton leagueId={league.leagueId} />
        </OverviewPanel>

        <DailyMoversPanel leagueId={league.leagueId} />

        <OverviewPanel
          title="Nächster Spieltag"
          icon={<CalendarClock size={16} />}
          badge={nextMatchdayQuery.data?.dayNumber != null ? `Spieltag ${nextMatchdayQuery.data.dayNumber}` : "—"}
          wide
        >
          {nextMatchdayQuery.isLoading ? (
            <Empty>Spielplan wird geladen …</Empty>
          ) : nextFixtures.length ? (
            <div className="overview-list overview-fixtures">
              {nextFixtures.map((fixture) => (
                <div key={fixture.id} className="overview-list__row overview-fixture-row">
                  <div>
                    <strong>{fixture.players}</strong>
                    <span>{fixture.club} · {fixture.kickoff ? formatKickoff(fixture.kickoff) : "Termin offen"}</span>
                  </div>
                  <b>{fixture.isHome ? "Heim gegen" : "Auswärts bei"} {fixture.opponent}</b>
                </div>
              ))}
            </div>
          ) : (
            <Empty>{nextMatchdayQuery.isError ? "Spielplan konnte nicht geladen werden." : "Kein kommender Spieltag gefunden."}</Empty>
          )}
        </OverviewPanel>
      </div>

      {(squadQuery.isError || marketQuery.isError || nextMatchdayQuery.isError) ? (
        <div className="overview-warning"><AlertTriangle size={15} /> Einige Live-Daten konnten nicht vollständig geladen werden. Mit „Alle Daten aktualisieren“ versuchst du es erneut.</div>
      ) : null}
      {reportOpen ? <PredictionReportDrawer leagueId={league.leagueId} onClose={() => setReportOpen(false)} /> : null}
    </div>
  );
}

/** Current time, refreshed every minute for the countdown. */
function useMinuteClock() {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 60_000);
    return () => window.clearInterval(timer);
  }, []);
  return now;
}

function OverviewPanel({ title, icon, badge, children, wide = false }: { title: string; icon: ReactNode; badge: string; children: ReactNode; wide?: boolean }) {
  return <section className={`overview-panel${wide ? " overview-panel--wide" : ""}`}><header><div>{icon}<span>{title}</span></div><b>{badge}</b></header>{children}</section>;
}

function Empty({ children }: { children: ReactNode }) {
  return <div className="overview-empty">{children}</div>;
}

function countdownLabel(seconds: number) {
  const days = Math.floor(seconds / 86_400);
  const hours = Math.floor((seconds % 86_400) / 3_600);
  const minutes = Math.floor((seconds % 3_600) / 60);
  if (days > 0) return `${days} ${days === 1 ? "Tag" : "Tage"} ${hours} Std.`;
  return hours > 0 ? `${hours} Std. ${minutes} Min.` : `${minutes} Min.`;
}

function remaining(seconds: number | null) {
  if (seconds == null) return "Ablauf unbekannt";
  return seconds <= 0 ? "läuft ab" : formatDuration(seconds);
}

function compactMoney(value: number | null) {
  return value == null ? NO_VALUE : compactMoneyFormatter.format(value);
}

function toneClass(value: number | null | undefined) {
  return `is-${toneOf(value)}`;
}
