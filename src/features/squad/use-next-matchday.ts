import { useQuery } from "@tanstack/react-query";
import { getLeagueNextMatchday } from "./api";

export function useNextMatchday(leagueId: string) {
  return useQuery({
    queryKey: ["league", "next-matchday", leagueId],
    queryFn: () => getLeagueNextMatchday(leagueId),
    staleTime: 10 * 60 * 1000,
  });
}
