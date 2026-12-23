/** Kickbase status codes. `st` can combine them as a bit mask, `stl` lists them. */
export const PLAYER_STATUS_CODES = [1, 2, 4, 8, 16, 32, 64, 128, 256] as const;

/** Injured, suspended, not in squad, not in league or absent. */
const UNAVAILABLE_STATUS_CODES = new Set([1, 8, 16, 32, 64, 128, 256]);

export function activeStatusCodes(status: number | null, statusList?: number[] | null): number[] {
  const fromList = statusList?.filter((code) => code > 0) ?? [];
  if (fromList.length) return [...new Set(fromList)];
  if (!status || status <= 0) return [];
  return PLAYER_STATUS_CODES.filter((code) => (status & code) === code);
}

export function isUnavailableStatus(status: number | null, statusList?: number[] | null): boolean {
  return activeStatusCodes(status, statusList).some((code) => UNAVAILABLE_STATUS_CODES.has(code));
}
