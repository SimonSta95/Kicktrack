import type { MatchdayStart } from "@/features/squad/types";

/**
 * Next matchday that has not started yet. The budget must be positive at its
 * first kickoff, whatever weekday that is.
 */
export function nextMatchdayStart(starts: MatchdayStart[], now: number): (MatchdayStart & { seconds: number }) | null {
  return starts
    .map((start) => ({ ...start, seconds: Math.floor((Date.parse(start.kickoff) - now) / 1000) }))
    .filter((start) => start.seconds > 0)
    .sort((a, b) => a.seconds - b.seconds)[0] ?? null;
}
