import { useMemo } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { addToWatchlist, getWatchlist, getWatchlistPlayerIds, markWatchlistRead, removeFromWatchlist } from "./api";

const POLL_INTERVAL = 5 * 60 * 1000;

const watchlistKey = (leagueId: string | null) => ["watchlist", "status", leagueId];
const watchedIdsKey = (leagueId: string | null) => ["watchlist", "ids", leagueId];

/** Current state and hints. Keeps polling while the window is in the background. */
export function useWatchlist(leagueId: string | null) {
  return useQuery({
    queryKey: watchlistKey(leagueId),
    queryFn: () => getWatchlist(leagueId!),
    enabled: Boolean(leagueId),
    staleTime: 60_000,
    refetchInterval: POLL_INTERVAL,
    refetchIntervalInBackground: true,
  });
}

/** Watched player IDs from the local database, without any Kickbase request. */
export function useWatchedPlayerIds(leagueId: string) {
  const query = useQuery({
    queryKey: watchedIdsKey(leagueId),
    queryFn: () => getWatchlistPlayerIds(leagueId),
    staleTime: Infinity,
  });
  return useMemo(() => new Set(query.data ?? []), [query.data]);
}

export function useToggleWatch(leagueId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ playerId, playerName, watched }: { playerId: string; playerName: string; watched: boolean }) => watched
      ? removeFromWatchlist(leagueId, playerId)
      : addToWatchlist(leagueId, playerId, playerName),
    onSettled: () => {
      void queryClient.invalidateQueries({ queryKey: watchlistKey(leagueId) });
      return queryClient.invalidateQueries({ queryKey: watchedIdsKey(leagueId) });
    },
  });
}

export function useMarkWatchlistRead(leagueId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (lastAlertId: number) => markWatchlistRead(leagueId, lastAlertId),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: watchlistKey(leagueId) }),
  });
}
