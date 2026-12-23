import { invoke } from "@tauri-apps/api/core";
import type { WatchlistResponse } from "./types";

export function getWatchlist(leagueId: string) {
  return invoke<WatchlistResponse>("watchlist", { leagueId });
}

export function getWatchlistPlayerIds(leagueId: string) {
  return invoke<string[]>("watchlist_player_ids", { leagueId });
}

export function addToWatchlist(leagueId: string, playerId: string, playerName: string) {
  return invoke<void>("watchlist_add", { leagueId, playerId, playerName });
}

export function removeFromWatchlist(leagueId: string, playerId: string) {
  return invoke<void>("watchlist_remove", { leagueId, playerId });
}

export function markWatchlistRead(leagueId: string, lastAlertId: number) {
  return invoke<void>("watchlist_mark_read", { leagueId, lastAlertId });
}
