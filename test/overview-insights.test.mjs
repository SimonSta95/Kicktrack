import test from "node:test";
import assert from "node:assert/strict";
import { pickMovers } from "../src/features/account/daily-movers-api.ts";
import { summarizePredictions } from "../src/features/analytics/prediction-report.ts";

const mover = (playerId, change, extra = {}) => ({
  playerId, name: playerId, teamId: null, marketValue: 1_000_000, change,
  ownerName: null, ownerIsSelf: false, onMarket: false, ...extra,
});

test("movers start with the biggest change and skip unchanged players", () => {
  const players = [mover("a", 10), mover("b", 50), mover("c", 0), mover("d", -5), mover("e", -90)];
  const { winners, losers } = pickMovers(players, "all", 1);
  assert.deepEqual(winners.map((player) => player.playerId), ["b"]);
  assert.deepEqual(losers.map((player) => player.playerId), ["e"]);
});

test("movers can be limited to the market or the own squad", () => {
  const players = [mover("a", 10, { onMarket: true }), mover("b", 50, { ownerIsSelf: true }), mover("c", 99)];
  assert.deepEqual(pickMovers(players, "market").winners.map((player) => player.playerId), ["a"]);
  assert.deepEqual(pickMovers(players, "mine").winners.map((player) => player.playerId), ["b"]);
});

test("prediction summary weighs days by their number of players", () => {
  const day = { date: "2026-12-20", baselineMeanError: null, comparedMeanError: null, baselineCount: 0 };
  const summary = summarizePredictions([
    { ...day, playerCount: 1, directionHits: 0, meanError: 100 },
    { ...day, playerCount: 3, directionHits: 3, meanError: 20, baselineMeanError: 40, comparedMeanError: 20, baselineCount: 3 },
  ]);
  assert.equal(summary.hitRate, 0.75);
  assert.equal(summary.meanError, 40);
  assert.equal(summary.versusBaseline, -0.5);
  assert.equal(summarizePredictions([]), null);
});
