import type { PlayerPosition } from "@/features/squad/types";

export type WatchlistPlayer = {
  playerId: string;
  name: string;
  firstName: string | null;
  teamId: string | null;
  portraitDataUrl: string | null;
  position: PlayerPosition;
  marketValue: number | null;
  marketValueChange24h: number | null;
  averagePoints: number | null;
  status: number | null;
  statusList: number[];
  statusText: string | null;
  listed: boolean;
  price: number | null;
  /** Unix seconds. */
  listingExpiresAt: number | null;
  available: boolean;
};

export type WatchAlert = {
  id: number;
  playerId: string;
  playerName: string;
  kind: "LISTED" | "EXPIRING" | "STATUS" | "VALUE" | string;
  message: string;
  /** Unix seconds. */
  createdAt: number;
  read: boolean;
};

export type WatchlistResponse = {
  players: WatchlistPlayer[];
  alerts: WatchAlert[];
};
