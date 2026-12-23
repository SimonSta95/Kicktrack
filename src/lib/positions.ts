import type { PlayerPosition } from "@/features/squad/types";

/** Kickbase position codes, also used as the sort order. */
export const POSITION_CODE: Record<PlayerPosition, number> = {
  GOALKEEPER: 1,
  DEFENDER: 2,
  MIDFIELDER: 3,
  FORWARD: 4,
  UNKNOWN: 5,
};

export const POSITION_LABEL: Record<PlayerPosition, string> = {
  GOALKEEPER: "TW",
  DEFENDER: "ABW",
  MIDFIELDER: "MF",
  FORWARD: "ST",
  UNKNOWN: "—",
};

export const POSITION_FILTERS: Array<{ value: "ALL" | PlayerPosition; label: string }> = [
  { value: "ALL", label: "Alle" },
  { value: "GOALKEEPER", label: "TW" },
  { value: "DEFENDER", label: "ABW" },
  { value: "MIDFIELDER", label: "MF" },
  { value: "FORWARD", label: "ST" },
];

/** Label for a numeric Kickbase position code. */
export function positionLabelOf(code: number | null) {
  const position = (Object.keys(POSITION_CODE) as PlayerPosition[]).find((key) => POSITION_CODE[key] === code);
  return POSITION_LABEL[position ?? "UNKNOWN"];
}
