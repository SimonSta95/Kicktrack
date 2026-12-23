import { invoke } from "@tauri-apps/api/core";

export type DailyMover = {
  playerId: string;
  name: string;
  teamId: string | null;
  marketValue: number;
  change: number;
  ownerName: string | null;
  ownerIsSelf: boolean;
  onMarket: boolean;
};

export type DailyMovers = {
  /** Largest gain first, largest loss last. */
  players: DailyMover[];
  managerCount: number;
  loadedManagerCount: number;
};

export type MoverScope = "all" | "market" | "mine";

export function getDailyMovers(leagueId: string) {
  return invoke<DailyMovers>("daily_movers", { leagueId });
}

/** Biggest gains and losses of the selected group, each starting with the biggest. */
export function pickMovers(players: DailyMover[], scope: MoverScope, count = 5) {
  const selected = players.filter((player) =>
    scope === "all" || (scope === "market" ? player.onMarket : player.ownerIsSelf));
  return {
    winners: selected.filter((player) => player.change > 0).sort((a, b) => b.change - a.change).slice(0, count),
    losers: selected.filter((player) => player.change < 0).sort((a, b) => a.change - b.change).slice(0, count),
  };
}
