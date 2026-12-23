import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { getMarketValueHistories, getPlayerRecentForms } from "./api";

const STALE_TIME = 30 * 60 * 1000;

/** Daily market values per player, loaded for the whole list in one request. */
export function useMarketValueHistories(leagueId: string, playerIds: string[]) {
  const ids = useSortedIds(playerIds);
  return useQuery({
    queryKey: ["analytics", "market-value-histories", leagueId, ids],
    queryFn: () => getMarketValueHistories(leagueId, ids),
    enabled: Boolean(leagueId && ids.length),
    staleTime: STALE_TIME,
  });
}

/** Points of the last matchdays per player, loaded for the whole list in one request. */
export function useRecentForms(leagueId: string, playerIds: string[]) {
  const ids = useSortedIds(playerIds);
  return useQuery({
    queryKey: ["analytics", "player-recent-forms", leagueId, ids],
    queryFn: () => getPlayerRecentForms(leagueId, ids),
    enabled: Boolean(leagueId && ids.length),
    staleTime: STALE_TIME,
    retry: false,
  });
}

function useSortedIds(playerIds: string[]) {
  return useMemo(() => [...new Set(playerIds.filter(Boolean))].sort(), [playerIds]);
}
