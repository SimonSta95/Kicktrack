export function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

/** Ascending sort order in which missing values count as the smallest. */
export function compareNullableNumbers(a: number | null, b: number | null) {
  if (a == null && b == null) return 0;
  if (a == null) return -1;
  if (b == null) return 1;
  return a - b;
}

export function pointsPerMillion(averagePoints: number | null, marketValue: number | null) {
  if (!isFiniteNumber(averagePoints) || !isFiniteNumber(marketValue) || marketValue <= 0) return null;
  return averagePoints / (marketValue / 1_000_000);
}
