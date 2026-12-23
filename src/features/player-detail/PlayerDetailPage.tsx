import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, ChevronRight } from "lucide-react";
import { PlayerStatusDetails } from "@/components/player-status/PlayerStatus";
import { useEscapeKey } from "@/hooks/use-escape-key";
import { formatCurrency, formatNumber, formatSignedCompactCurrency, toneOf, type Tone } from "@/lib/format";
import { pointsPerMillion } from "@/lib/numbers";
import { lastNameOf } from "@/lib/player-name";
import { getBundledTeamLogo } from "@/lib/team-assets";
import { useFixtureOutlook } from "../analytics/use-fixture-outlook";
import { estimateFairValue } from "../fair-value/fair-value-model";
import { useFairValueModel } from "../fair-value/use-fair-value-model";
import type { NextFixture } from "../squad/types";
import { useNextMatchday } from "../squad/use-next-matchday";
import { WatchButton } from "../watchlist/WatchButton";
import { AnalyticsOverview, PointsAnalysisSection } from "./AnalysisSections";
import { getPlayerDetail, getPlayerPerformanceBreakdown } from "./api";
import { FixtureOutlookSection, NextFixtureCard } from "./FixtureSections";
import { MarketValueSection } from "./MarketValueSection";
import { BreakdownSection, PerformanceSection } from "./PerformanceSection";
import { TransfersSection } from "./TransfersSection";
import type { PerformanceBreakdown, PlayerDetailRequest, PlayerDetailResponse } from "./types";
import "./player-detail.css";

export function PlayerDetailPage({ request, onClose }: { request: PlayerDetailRequest; onClose: () => void }) {
  const queryClient = useQueryClient();
  const detailQuery = useQuery({
    queryKey: ["player-detail", request.leagueId, request.playerId],
    queryFn: () => getPlayerDetail(request.leagueId, request.playerId),
    staleTime: 0,
    refetchOnMount: "always",
  });
  const [selectedDay, setSelectedDay] = useState<number | null>(null);
  useEffect(() => {
    if (detailQuery.data && request.playerId) {
      void queryClient.invalidateQueries({ queryKey: ["analytics", "market-value-histories"] });
    }
  }, [detailQuery.dataUpdatedAt, request.playerId, queryClient]);

  useEffect(() => {
    setSelectedDay(null);
  }, [request.playerId]);

  useEscapeKey(onClose);

  const breakdownQuery = useQuery({
    queryKey: ["player-breakdown", request.leagueId, request.playerId, selectedDay],
    queryFn: () => getPlayerPerformanceBreakdown(request.leagueId, request.playerId, selectedDay!),
    enabled: selectedDay != null,
  });

  return (
    <section className="player-detail player-detail--page" aria-label="Spielerdetails">
      {detailQuery.isLoading || !detailQuery.data ? (
        <DetailState error={detailQuery.isError} retry={() => detailQuery.refetch()} onClose={onClose} />
      ) : (
        <PlayerDetailContent
          data={detailQuery.data}
          leagueId={request.leagueId}
          contextLabel={request.context?.label}
          selectedDay={selectedDay}
          setSelectedDay={setSelectedDay}
          breakdown={breakdownQuery.data}
          breakdownLoading={breakdownQuery.isLoading}
          breakdownError={breakdownQuery.isError}
          onClose={onClose}
        />
      )}
    </section>
  );
}

type PlayerDetailContentProps = {
  data: PlayerDetailResponse;
  leagueId: string;
  contextLabel?: string;
  selectedDay: number | null;
  setSelectedDay: Dispatch<SetStateAction<number | null>>;
  breakdown: PerformanceBreakdown | undefined;
  breakdownLoading: boolean;
  breakdownError: boolean;
  onClose: () => void;
};

function PlayerDetailContent({ data, leagueId, contextLabel, selectedDay, setSelectedDay, breakdown, breakdownLoading, breakdownError, onClose }: PlayerDetailContentProps) {
  const player = data.player;
  const teamLogo = getBundledTeamLogo(player.teamId);
  const fixturesQuery = useNextMatchday(leagueId);
  const { query: fairValueQuery, model: fairValueModel } = useFairValueModel(leagueId);
  const fixtureOutlookQuery = useFixtureOutlook();
  const nextFixture = useMemo(() => findFixture(player.teamId, fixturesQuery.data?.fixtures ?? []), [fixturesQuery.data?.fixtures, player.teamId]);
  const fairValue = useMemo(() => estimateFairValue(fairValueModel, {
    position: player.position,
    marketValue: player.marketValue,
    averagePoints: player.averagePoints,
    totalPoints: player.pointsTotal,
  }), [fairValueModel, player.averagePoints, player.marketValue, player.pointsTotal, player.position]);
  const outlook = useMemo(() => player.teamId ? (fixtureOutlookQuery.data?.fixturesByTeam[player.teamId] ?? []).slice(0, 5) : [], [fixtureOutlookQuery.data?.fixturesByTeam, player.teamId]);
  return (
    <>
      <header className="player-detail__header">
        <div className="player-detail__identity">
          <div className="player-detail__portrait">
            {player.portraitDataUrl ? <img src={player.portraitDataUrl} alt="" /> : <span>{player.name.slice(0, 1)}</span>}
          </div>
          <div className="player-detail__title-wrap">
            {contextLabel ? <button type="button" className="player-detail__context" onClick={onClose}><ArrowLeft size={13} /> {contextLabel}</button> : <span className="player-detail__eyebrow">Spieler</span>}
            <div className="player-detail__name-line">
              {teamLogo ? <img src={teamLogo} className="player-detail__team-logo" alt="" /> : null}
              <h2>{player.firstName ? <span className="player-detail__first-name">{player.firstName} </span> : null}{lastNameOf(player.name, player.firstName)}</h2>
            </div>
            <span className="player-detail__club">{player.clubName ?? "Bundesliga"}</span>
            <PlayerStatusDetails status={player.status} statusList={player.statusList} statusText={player.statusText} compact={false} />
          </div>
        </div>
        <div className="player-detail__actions">
          <WatchButton leagueId={leagueId} playerId={player.id} playerName={player.name} showLabel />
          <button type="button" className="player-detail__back" onClick={onClose} aria-label="Zurück"><ArrowLeft size={17} /> Zurück</button>
        </div>
      </header>

      <div className="player-detail__metrics">
        <Metric label="Marktwert" value={formatCurrency(player.marketValue)} />
        <Metric label="24 Std." value={formatSignedCompactCurrency(player.marketValueChange24h)} tone={toneOf(player.marketValueChange24h)} />
        <Metric label="Punkte" value={formatNumber(player.pointsTotal)} />
        <Metric label="Ø Punkte" value={formatNumber(player.averagePoints, 1)} />
        <Metric label="Pkt/Mio" value={formatNumber(pointsPerMillion(player.averagePoints, player.marketValue), 1)} />
        <Metric
          label="Fair Value"
          value={formatCurrency(fairValue?.fairValue)}
          subvalue={fairValue
            ? `Marktwert ${formatNumber(Math.abs(fairValue.gap) * 100, 0)} % ${fairValue.gap < 0 ? "darunter" : "darüber"}${fairValue.reliable ? "" : " · wenige Einsätze"}`
            : fairValueQuery.isLoading ? "Wird geladen …" : "zu wenig Daten"}
          tone={!fairValue?.reliable || fairValue.rating === "fair" ? "neutral" : fairValue.rating === "cheap" ? "positive" : "negative"}
        />
      </div>

      <div className="player-detail__scroll">
        <NextFixtureCard fixture={nextFixture} teamId={player.teamId} dayNumber={fixturesQuery.data?.dayNumber ?? null} loading={fixturesQuery.isLoading} />
        <FixtureOutlookSection items={outlook} position={player.position} quality={fixtureOutlookQuery.data?.dataQuality ?? null} completedMatches={fixtureOutlookQuery.data?.completedMatches ?? 0} loading={fixtureOutlookQuery.isLoading} />
        <AnalyticsOverview leagueId={leagueId} playerId={player.id} marketValues={data.marketValues} performance={data.performance} marketValue={player.marketValue} currentDelta={player.marketValueChange24h} />
        <MarketValueSection points={data.marketValues} />
        <TransfersSection transfers={data.transfers} available={data.transfersAvailable} marketValues={data.marketValues} />
        <PerformanceSection entries={data.performance} selectedDay={selectedDay} onSelect={setSelectedDay} />
        <PointsAnalysisSection entries={data.performance} />
        {selectedDay != null ? (
          <BreakdownSection day={selectedDay} data={breakdown} loading={breakdownLoading} error={breakdownError} />
        ) : null}
      </div>
    </>
  );
}

function findFixture(teamId: string | null, fixtures: NextFixture[]) {
  if (!teamId) return null;
  return fixtures.find((fixture) => fixture.homeTeamId === teamId || fixture.awayTeamId === teamId) ?? null;
}

function DetailState({ error, retry, onClose }: { error: boolean; retry: () => void; onClose: () => void }) {
  return <div className="player-detail__state"><button className="player-detail__back player-detail__back--state" onClick={onClose}><ArrowLeft size={17}/> Zurück</button><strong>{error ? "Spieler konnte nicht geladen werden." : "Spieler wird geladen …"}</strong>{error ? <button type="button" onClick={retry}>Erneut versuchen <ChevronRight size={14}/></button> : null}</div>;
}

function Metric({ label, value, subvalue, tone: metricTone = "neutral" }: { label: string; value: string; subvalue?: string; tone?: Tone }) { return <div><span>{label}</span><strong className={`tone-${metricTone}`}>{value}</strong>{subvalue ? <small className="player-detail__metric-sub">{subvalue}</small> : null}</div>; }
