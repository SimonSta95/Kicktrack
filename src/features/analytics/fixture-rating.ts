export type FixtureOutlookItem = {
  dayNumber: number;
  matchId: string;
  teamId: string;
  opponentId: string;
  opponentName: string;
  isHome: boolean;
  kickoff: string | null;
  opponentAttackIndex: number;
  opponentDefenseIndex: number;
};

export type FixtureOutlookResponse = {
  fixturesByTeam: Record<string, FixtureOutlookItem[]>;
  completedMatches: number;
  dataQuality: "LOW" | "MEDIUM" | "HIGH";
};

export type FixtureRating = FixtureOutlookItem & {
  favorability: number;
  label: "Sehr gut" | "Gut" | "Neutral" | "Schwer" | "Sehr schwer";
};

const GOALKEEPER = 1;
const DEFENDER = 2;
const FORWARD = 4;

/** Rates a fixture from 1 (hard) to 10 (favourable) for a Kickbase position code. */
export function rateFixture(item: FixtureOutlookItem, position: number | null): FixtureRating {
  // Defense index >1 = opponent concedes more than average -> good for attackers.
  // Attack index >1 = opponent scores more than average -> bad for defenders/GKs.
  const againstAttack = 1 / Math.max(0.55, item.opponentAttackIndex);
  let raw: number;
  if (position === GOALKEEPER || position === DEFENDER) raw = againstAttack;
  else if (position === FORWARD) raw = item.opponentDefenseIndex;
  else raw = (item.opponentDefenseIndex + againstAttack) / 2;

  // Small home edge, deliberately weaker than the team-strength signal.
  raw *= item.isHome ? 1.06 : 0.96;
  const favorability = Math.round(Math.min(10, Math.max(1, 5.5 + (raw - 1) * 8)) * 10) / 10;
  return { ...item, favorability, label: ratingLabel(favorability) };
}

export function averageFixtureRating(items: FixtureOutlookItem[], position: number | null) {
  if (!items.length) return null;
  const sum = items.reduce((total, item) => total + rateFixture(item, position).favorability, 0);
  return sum / items.length;
}

function ratingLabel(favorability: number): FixtureRating["label"] {
  if (favorability >= 7.5) return "Sehr gut";
  if (favorability >= 6.2) return "Gut";
  if (favorability >= 4.5) return "Neutral";
  if (favorability >= 3.2) return "Schwer";
  return "Sehr schwer";
}
