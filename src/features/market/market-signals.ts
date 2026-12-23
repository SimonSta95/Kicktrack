import type { MarketDynamics } from "../analytics/player-analytics";
import type { MarketValuePoint } from "../player-detail/types";
import { isDateOlderThan } from "../../lib/date-only.ts";
import { pointsPerMillion } from "../../lib/numbers.ts";
import type { MarketEntry } from "./types";

const EFFICIENT_AVERAGE_POINTS = 70;
const EFFICIENT_POINTS_PER_MILLION = 8;

/**
 * Kickbase's market list sometimes omits the 24h change or reports 0 although
 * the stored daily 22:00 values moved. Use the real daily step in that case.
 */
export function withDailyChange(entry: MarketEntry, history: MarketValuePoint[]): MarketEntry {
  const fallback = latestDailyMarketValueDelta(history);
  const reported = entry.marketValueChange24h;
  const useFallback = fallback != null && (reported == null || (reported === 0 && fallback !== 0));
  return useFallback ? { ...entry, marketValueChange24h: fallback } : entry;
}

function latestDailyMarketValueDelta(history: MarketValuePoint[]) {
  const points = history
    .filter((point) => Number.isFinite(point.value) && Boolean(point.date))
    .slice()
    .sort((a, b) => a.date.localeCompare(b.date));

  if (points.length < 2) return null;
  const latest = points[points.length - 1];
  // Never turn weeks-old local history into a misleading "24H" change.
  if (isDateOlderThan(latest.date, 2)) return null;
  let previousIndex = points.length - 2;
  while (previousIndex >= 0 && points[previousIndex].date === latest.date) previousIndex -= 1;
  if (previousIndex < 0) return null;
  return latest.value - points[previousIndex].value;
}

export function isRising(dynamics: MarketDynamics | undefined) {
  return dynamics?.code === "TURNING_UP" || dynamics?.code === "ACCELERATING_UP" || dynamics?.code === "STABLE_UP";
}

export function isEfficient(entry: MarketEntry) {
  const perMillion = pointsPerMillion(entry.averagePoints, entry.marketValue);
  return (entry.averagePoints ?? 0) >= EFFICIENT_AVERAGE_POINTS && perMillion != null && perMillion >= EFFICIENT_POINTS_PER_MILLION;
}
