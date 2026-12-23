export type FairValueDatasetPlayer = {
  playerId: string;
  name: string;
  firstName: string | null;
  position: number;
  marketValue: number;
  averagePoints: number;
  totalPoints: number;
  status: number;
  ownerId: string | null;
  ownerName: string | null;
  ownerIsSelf: boolean;
  onMarket: boolean;
};

export type FairValueDatasetResponse = {
  players: FairValueDatasetPlayer[];
  managerCount: number;
  loadedManagerCount: number;
  unavailableManagerCount: number;
};

export type FairValueRating = "cheap" | "fair" | "expensive";

export type RatedFairValuePlayer = FairValueDatasetPlayer & {
  games: number;
  fairValue: number;
  gap: number;
  rating: FairValueRating;
};

/** Fair value of a single player that need not be part of the model. */
export type FairValueEstimate = {
  fairValue: number;
  /** Market value relative to the fair value: -0.2 means 20 % cheaper. */
  gap: number;
  rating: FairValueRating;
  /** False if the player has too few matches for a dependable rating. */
  reliable: boolean;
};

export type FairValueCurvePoint = {
  points: number;
  value: number;
};

/** Fitted market value by position and average points. */
export type FairValueCurve = {
  offsets: Map<number, number>;
  low: number;
  shape: number[];
};

export type FairValueModel = {
  curve: FairValueCurve;
  players: RatedFairValuePlayer[];
  curves: Record<number, FairValueCurvePoint[]>;
  minGames: number;
  band: number;
  typicalGap: number;
  sourceCount: number;
};
