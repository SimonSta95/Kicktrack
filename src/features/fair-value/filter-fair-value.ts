import type { FairValueRating, RatedFairValuePlayer } from "./types.ts";

export type FairValueScope = "all" | "market" | "mine";

type Filters = {
  scope: FairValueScope;
  position: number;
  fitOnly: boolean;
  rating: "all" | FairValueRating;
  ownPlayerIds: ReadonlySet<string>;
};

export function filterFairValuePlayers(players: RatedFairValuePlayer[], filters: Filters) {
  return players.filter((player) => {
    if (filters.position && player.position !== filters.position) return false;
    if (filters.fitOnly && player.status !== 0) return false;
    if (filters.scope === "market" && !player.onMarket) return false;
    if (filters.scope === "mine" && !filters.ownPlayerIds.has(player.playerId)) return false;
    return filters.rating === "all" || player.rating === filters.rating;
  });
}
