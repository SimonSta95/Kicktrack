import test from "node:test";
import assert from "node:assert/strict";
import { FORMATIONS, bestLineup, projectPlayer, simulateTransfer } from "../src/features/planning/planning-model.ts";

function player(id, position, points, marketValue = 5_000_000) {
  return {
    id, name: id, firstName: null, teamId: "home", position, marketValue,
    averagePoints: points, status: 0, statusList: [], statusText: null, source: "squad",
  };
}

function projected(id, position, points, marketValue) {
  return projectPlayer(player(id, position, points, marketValue), undefined, [{
    matchId: "m", homeTeamId: "home", awayTeamId: "away", homeTeamName: "H", awayTeamName: "A", kickoff: null,
  }]);
}

function fullSquad() {
  return [
    projected("g1", "GOALKEEPER", 70, 4_000_000), projected("g2", "GOALKEEPER", 40, 2_000_000),
    ...Array.from({ length: 6 }, (_, i) => projected(`d${i}`, "DEFENDER", 80 - i * 5, 6_000_000 - i * 300_000)),
    ...Array.from({ length: 6 }, (_, i) => projected(`m${i}`, "MIDFIELDER", 90 - i * 5, 7_000_000 - i * 300_000)),
    ...Array.from({ length: 4 }, (_, i) => projected(`f${i}`, "FORWARD", 85 - i * 5, 8_000_000 - i * 300_000)),
  ];
}

test("optimizer respects the selected formation", () => {
  const lineup = bestLineup(fullSquad(), FORMATIONS.find((item) => item.id === "4-4-2"));
  assert.ok(lineup);
  assert.equal(lineup.length, 11);
  assert.equal(lineup.filter((entry) => entry.position === "DEFENDER").length, 4);
  assert.equal(lineup.filter((entry) => entry.position === "MIDFIELDER").length, 4);
  assert.equal(lineup.filter((entry) => entry.position === "FORWARD").length, 2);
});

test("projection blends recent form and discounts unavailable players", () => {
  const base = player("p", "MIDFIELDER", 100);
  const fit = projectPlayer(base, [{ dayNumber: 1, points: 140, minutes: 90, status: 0, homeTeamId: null, awayTeamId: null, homeGoals: null, awayGoals: null, playerTeamId: null }], []);
  const unavailable = projectPlayer({ ...base, statusText: "Verletzt" }, undefined, []);
  assert.ok(fit.expectedPoints > 100);
  assert.ok(unavailable.expectedPoints < 20);
});

test("transfer simulation finds a valid sale for a full squad", () => {
  const squad = fullSquad();
  const purchase = projected("new", "MIDFIELDER", 130, 12_000_000);
  const result = simulateTransfer(squad, purchase, 12_000_000, 7_000_000, FORMATIONS[3]);
  assert.ok(result);
  assert.equal(result.sales.length, 1);
  assert.ok(result.remainingBudget >= 0);
  assert.ok(result.lineup.some((entry) => entry.id === "new"));
});

test("injured and suspended players are discounted by status code without a text", () => {
  const factor = (status, statusList = []) => projectPlayer({ ...player("x", "FORWARD", 100), status, statusList }, undefined, []).availabilityFactor;
  for (const code of [1, 8, 16, 32, 64, 128, 256]) assert.equal(factor(code), 0.15, `status ${code}`);
  assert.equal(factor(0, [1]), 0.15);
  assert.equal(factor(3), 0.15);
  assert.equal(factor(2), 0.65);
  assert.equal(factor(4), 0.65);
  assert.equal(factor(0), 1);
});

test("a squad without a goalkeeper still gets a lineup and a transfer simulation", () => {
  const formation = FORMATIONS.find((item) => item.id === "4-4-2");
  const squad = fullSquad().filter((entry) => entry.position !== "GOALKEEPER");
  assert.equal(bestLineup(squad, formation).length, 10);
  const keeper = projected("new", "GOALKEEPER", 60, 3_000_000);
  const result = simulateTransfer(squad, keeper, 3_000_000, 5_000_000, formation);
  assert.equal(result.lineup.length, 11);
  assert.ok(result.pointsDelta > 0);
});

test("tells an away match from a missing match and a missing fixture list", () => {
  const fixture = { matchId: "m", homeTeamId: "x", awayTeamId: "home", homeTeamName: "X", awayTeamName: "H", kickoff: null };
  const base = player("p", "MIDFIELDER", 100);
  assert.equal(projectPlayer(base, undefined, [{ ...fixture, homeTeamId: "home", awayTeamId: "x" }]).venue, "home");
  assert.equal(projectPlayer(base, undefined, [fixture]).venue, "away");
  assert.equal(projectPlayer(base, undefined, [{ ...fixture, awayTeamId: "y" }]).venue, "none");
  assert.equal(projectPlayer(base, undefined, []).venue, "unknown");
});
