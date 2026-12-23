import test from "node:test";
import assert from "node:assert/strict";
import { analyzeMarketDynamics } from "../src/features/analytics/player-analytics.ts";
import { latestMarketValueRefreshDate } from "../src/lib/date-only.ts";

const history = [
  { date: "2026-12-19", value: 1_000_000 },
  { date: "2026-12-20", value: 1_100_000 },
  { date: "2026-12-21", value: 1_400_000 },
];

test("refresh date switches at 22:00 Berlin time", () => {
  assert.equal(latestMarketValueRefreshDate(new Date("2026-12-22T20:59:00Z")), "2026-12-21");
  assert.equal(latestMarketValueRefreshDate(new Date("2026-12-22T21:00:00Z")), "2026-12-22");
  assert.equal(latestMarketValueRefreshDate(new Date("2026-07-01T19:59:00Z")), "2026-06-30");
  assert.equal(latestMarketValueRefreshDate(new Date("2026-07-01T20:00:00Z")), "2026-07-01");
});

test("the latest step is counted once before the evening refresh", () => {
  const result = analyzeMarketDynamics(history, 1_400_000, 300_000, new Date("2026-12-22T15:00:00Z"));
  assert.deepEqual(result.recentSteps, [100_000, 300_000]);
  assert.equal(result.streak, 2);
});

test("the live delta extends the history after the evening refresh", () => {
  const now = new Date("2026-12-22T21:30:00Z");
  const expected = [100_000, 300_000, 50_000];
  assert.deepEqual(analyzeMarketDynamics(history, 1_450_000, 50_000, now).recentSteps, expected);
  const updated = [...history, { date: "2026-12-22", value: 1_450_000 }];
  assert.deepEqual(analyzeMarketDynamics(updated, 1_450_000, 50_000, now).recentSteps, expected);
});

test("stale live values right after 22:00 do not repeat the previous step", () => {
  const result = analyzeMarketDynamics(history, 1_400_000, 300_000, new Date("2026-12-22T21:01:00Z"));
  assert.deepEqual(result.recentSteps, [100_000, 300_000]);
});

test("a lagging history still receives the live delta", () => {
  const result = analyzeMarketDynamics(history.slice(0, 2), 1_400_000, 300_000, new Date("2026-12-22T15:00:00Z"));
  assert.deepEqual(result.recentSteps, [100_000, 300_000]);
});
