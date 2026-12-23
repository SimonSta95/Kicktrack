import { useQuery } from "@tanstack/react-query";
import { getLeagueAccountContext } from "@/features/account/api";
import { getLeagueMarket } from "@/features/market/api";
import { getLeagueSquad } from "@/features/squad/api";

/*
 * The core data of the active league. Pages and drawers share these cache
 * entries; an invalidation of the key refreshes all of them.
 */
type Options = { enabled?: boolean; staleTime?: number; refetchOnMount?: boolean | "always"; refetchInterval?: number };

export function useSquadQuery(leagueId: string, options: Options = {}) {
  return useQuery({ queryKey: ["squad", leagueId], queryFn: () => getLeagueSquad(leagueId), ...options });
}

export function useMarketQuery(leagueId: string, options: Options = {}) {
  return useQuery({ queryKey: ["market", leagueId], queryFn: () => getLeagueMarket(leagueId), ...options });
}

export function useAccountQuery(leagueId: string, options: Options = {}) {
  return useQuery({ queryKey: ["account", "league", leagueId], queryFn: () => getLeagueAccountContext(leagueId), ...options });
}
