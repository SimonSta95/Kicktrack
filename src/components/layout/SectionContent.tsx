import { lazy, type ReactNode } from "react";
import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import type { SectionId } from "@/app/sections";
import { getLeagueOverview } from "@/features/league/api";
import { useAccountQuery, useMarketQuery, useSquadQuery } from "@/hooks/use-league-data";
import { errorMessage } from "@/lib/error-message";
import { ContentLoading, InlineError, TableLoading } from "./ShellStates";

const AccountOverviewPage = lazy(() => import("@/features/account/AccountOverviewPage").then((module) => ({ default: module.AccountOverviewPage })));
const LeaguePage = lazy(() => import("@/features/league/LeaguePage").then((module) => ({ default: module.LeaguePage })));
const SquadPage = lazy(() => import("@/features/squad/SquadPage").then((module) => ({ default: module.SquadPage })));
const MarketPage = lazy(() => import("@/features/market/MarketPage").then((module) => ({ default: module.MarketPage })));
const FairValuePage = lazy(() => import("@/features/fair-value/FairValuePage").then((module) => ({ default: module.FairValuePage })));
const PlannerPage = lazy(() => import("@/features/planning/PlannerPage").then((module) => ({ default: module.PlannerPage })));
const LiveMatchdayPage = lazy(() => import("@/features/live/LiveMatchdayPage").then((module) => ({ default: module.LiveMatchdayPage })));
const WatchlistPage = lazy(() => import("@/features/watchlist/WatchlistPage").then((module) => ({ default: module.WatchlistPage })));
const FixturesPage = lazy(() => import("@/features/fixtures/FixturesPage").then((module) => ({ default: module.FixturesPage })));

export function SectionContent({ section, leagueId }: { section: SectionId; leagueId: string }) {
  switch (section) {
    case "overview": return <OverviewSection leagueId={leagueId} />;
    case "squad": return <SquadSection leagueId={leagueId} />;
    case "league": return <LeagueSection leagueId={leagueId} />;
    case "market": return <MarketSection leagueId={leagueId} />;
    // Lineup and simulated transfer belong to one league only.
    case "planner": return <PlannerPage key={leagueId} leagueId={leagueId} />;
    case "live": return <LiveMatchdayPage leagueId={leagueId} />;
    case "watchlist": return <WatchlistPage leagueId={leagueId} />;
    case "fair-value": return <FairValuePage leagueId={leagueId} />;
    case "fixtures": return <FixturesPage leagueId={leagueId} />;
  }
}

function OverviewSection({ leagueId }: { leagueId: string }) {
  const query = useAccountQuery(leagueId);
  return <QueryContent query={query} loading={<ContentLoading />}>{(league) => <AccountOverviewPage league={league} />}</QueryContent>;
}

function SquadSection({ leagueId }: { leagueId: string }) {
  const query = useSquadQuery(leagueId);
  return <QueryContent query={query} loading={<TableLoading />}>{(squad) => <SquadPage players={squad.players} leagueId={leagueId} />}</QueryContent>;
}

function LeagueSection({ leagueId }: { leagueId: string }) {
  const query = useQuery({
    queryKey: ["league", "overview", leagueId],
    queryFn: () => getLeagueOverview(leagueId),
    staleTime: 0,
    refetchOnMount: "always",
    refetchOnWindowFocus: true,
  });
  return <QueryContent query={query} loading={<TableLoading />}>{(league) => <LeaguePage managers={league.managers} leagueId={leagueId} />}</QueryContent>;
}

function MarketSection({ leagueId }: { leagueId: string }) {
  const query = useMarketQuery(leagueId, { refetchInterval: 60_000 });
  return <QueryContent query={query} loading={<TableLoading />}>{(market) => <MarketPage entries={market.entries} leagueId={leagueId} />}</QueryContent>;
}

/** Cached data stays visible when a later refresh fails. */
function QueryContent<T>({ query, loading, children }: {
  query: UseQueryResult<T>;
  loading: ReactNode;
  children: (data: T) => ReactNode;
}) {
  if (query.data !== undefined) return children(query.data);
  if (query.isError) {
    return <InlineError message={errorMessage(query.error, "Kickbase hat die Anfrage nicht wie erwartet beantwortet.")} retry={() => query.refetch()} />;
  }
  return loading;
}
