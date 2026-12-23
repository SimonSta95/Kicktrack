import test from "node:test";
import assert from "node:assert/strict";
import { rateFixture } from "../src/features/analytics/fixture-rating.ts";
import { buildFixtureGrid } from "../src/features/fixtures/fixture-grid.ts";

function fixture(day, teamId, opponentId, { attack = 1, defense = 1, isHome = true } = {}) {
  return {
    dayNumber: day, matchId: `${day}-${teamId}`, teamId, opponentId, opponentName: `T${opponentId}`,
    isHome, kickoff: null, opponentAttackIndex: attack, opponentDefenseIndex: defense,
  };
}

const league = {
  1: [fixture(3, "1", "2"), fixture(10, "1", "2", { attack: 0.6 }), fixture(11, "1", "3", { attack: 0.6 })],
  2: [fixture(3, "2", "1"), fixture(10, "2", "1", { attack: 1.8 }), fixture(11, "2", "4")],
  3: [fixture(10, "3", "4"), fixture(11, "3", "1")],
  4: [fixture(10, "4", "3")],
  5: [fixture(10, "5", "1")],
  6: [],
};

test("rates fixtures by position", () => {
  const strongAttackWeakDefense = fixture(1, "1", "2", { attack: 1.6, defense: 1.4 });
  assert.ok(rateFixture(strongAttackWeakDefense, 2).favorability < 4);
  assert.ok(rateFixture(strongAttackWeakDefense, 4).favorability > 8);
});

test("shows regular matchdays as columns and postponed matches separately", () => {
  const grid = buildFixtureGrid(league, 2);
  assert.deepEqual(grid.matchdays, [10, 11]);
  const first = grid.rows.find((row) => row.teamId === "1");
  assert.deepEqual(first.open.map((item) => item.dayNumber), [3]);
  assert.equal(first.teamName, "T1");
  assert.equal(grid.rows.find((row) => row.teamId === "4").cells[1], null);
  assert.equal(grid.rows.some((row) => row.teamId === "6"), false);
});

test("sorts the easiest schedule first and limits the matchdays", () => {
  const grid = buildFixtureGrid(league, 2, 1);
  assert.deepEqual(grid.matchdays, [10]);
  assert.equal(grid.rows[0].teamId, "1");
  assert.equal(grid.rows.at(-1).teamId, "2");
});

test("handles an empty schedule", () => {
  assert.deepEqual(buildFixtureGrid({}, 4), { matchdays: [], rows: [] });
});
