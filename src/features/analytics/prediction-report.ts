import { invoke } from "@tauri-apps/api/core";

export type PredictionDay = {
  date: string;
  playerCount: number;
  directionHits: number;
  meanError: number;
  baselineMeanError: number | null;
  comparedMeanError: number | null;
  baselineCount: number;
};

export type PredictionResult = {
  playerId: string;
  name: string;
  predictedDelta: number;
  actualDelta: number;
  directionHit: boolean;
};

export type PredictionReport = {
  /** Newest day first, at most 30 days. */
  days: PredictionDay[];
  latest: PredictionResult[];
};

export type PredictionSummary = {
  playerCount: number;
  hitRate: number;
  meanError: number;
  /** Forecast error relative to the simple guess: -0.1 means 10 % smaller. */
  versusBaseline: number | null;
};

export function getPredictionReport(leagueId: string) {
  return invoke<PredictionReport>("prediction_report", { leagueId });
}

/** Every forecast counts the same, so days with more players weigh more. */
export function summarizePredictions(days: PredictionDay[]): PredictionSummary | null {
  const total = (value: (day: PredictionDay) => number) => days.reduce((sum, day) => sum + value(day), 0);
  const playerCount = total((day) => day.playerCount);
  if (!playerCount) return null;
  const compared = days.filter((day) => day.baselineMeanError != null && day.comparedMeanError != null);
  const baselineError = compared.reduce((sum, day) => sum + day.baselineMeanError! * day.baselineCount, 0);
  const forecastError = compared.reduce((sum, day) => sum + day.comparedMeanError! * day.baselineCount, 0);
  return {
    playerCount,
    hitRate: total((day) => day.directionHits) / playerCount,
    meanError: total((day) => day.meanError * day.playerCount) / playerCount,
    versusBaseline: baselineError > 0 ? forecastError / baselineError - 1 : null,
  };
}
