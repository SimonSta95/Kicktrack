import { useMemo } from "react";
import { analyzeMarketDynamics } from "./player-analytics";
import type { MvPredictionInput } from "./mv-prediction";
import { useMarketValueHistories } from "./use-player-histories";

export function useMarketDynamics(leagueId: string, players: MvPredictionInput[]) {
  const ids = useMemo(() => players.map((player) => player.playerId), [players]);
  const { data: histories } = useMarketValueHistories(leagueId, ids);

  return useMemo(() => new Map(players.map((player) => [
    player.playerId,
    analyzeMarketDynamics(histories?.[player.playerId] ?? [], player.marketValue, player.marketValueChange24h),
  ])), [histories, players]);
}
