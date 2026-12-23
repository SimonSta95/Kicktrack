import { averageFixtureRating, rateFixture, type FixtureOutlookItem, type FixtureRating } from "../analytics/fixture-rating.ts";

export type FixtureGridRow = {
  teamId: string;
  teamName: string;
  /** One entry per matchday of the grid, null without a fixture. */
  cells: Array<FixtureRating | null>;
  /** Postponed matches and the remainder of a running matchday. */
  open: FixtureRating[];
  average: number;
};

export type FixtureGrid = {
  matchdays: number[];
  rows: FixtureGridRow[];
};

/**
 * Arranges the upcoming fixtures as teams × matchdays, easiest schedule first.
 * A matchday gets its own column only if at least half of the teams still play
 * in it. Single leftovers would otherwise take up a nearly empty column.
 */
export function buildFixtureGrid(
  fixturesByTeam: Record<string, FixtureOutlookItem[]>,
  position: number,
  matchdayCount = 5,
): FixtureGrid {
  const teamIds = Object.keys(fixturesByTeam).filter((teamId) => fixturesByTeam[teamId].length);
  const teamNames = new Map<string, string>();
  const teamsPerDay = new Map<number, number>();
  for (const teamId of teamIds) {
    for (const item of fixturesByTeam[teamId]) teamNames.set(item.opponentId, item.opponentName);
    for (const day of new Set(fixturesByTeam[teamId].map((item) => item.dayNumber))) {
      teamsPerDay.set(day, (teamsPerDay.get(day) ?? 0) + 1);
    }
  }
  const matchdays = [...teamsPerDay]
    .filter(([, teams]) => teams * 2 >= teamIds.length)
    .map(([day]) => day)
    .sort((a, b) => a - b)
    .slice(0, matchdayCount);

  const rows = teamIds.flatMap((teamId): FixtureGridRow[] => {
    const items = fixturesByTeam[teamId];
    const cells = matchdays.map((day) => items.find((item) => item.dayNumber === day) ?? null);
    const open = items.filter((item) => !matchdays.includes(item.dayNumber) && item.dayNumber < (matchdays[0] ?? Infinity));
    const average = averageFixtureRating([...open, ...cells.filter((item) => item !== null)], position);
    if (average == null) return [];
    return [{
      teamId,
      teamName: teamNames.get(teamId) ?? `Team ${teamId}`,
      cells: cells.map((item) => item && rateFixture(item, position)),
      open: open.map((item) => rateFixture(item, position)),
      average,
    }];
  });
  rows.sort((a, b) => b.average - a.average || a.teamName.localeCompare(b.teamName, "de"));
  return { matchdays, rows };
}
