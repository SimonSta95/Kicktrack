import test from "node:test";
import assert from "node:assert/strict";
import { buildFairValueModel, estimateFairValue } from "../src/features/fair-value/fair-value-model.ts";
import { filterFairValuePlayers } from "../src/features/fair-value/filter-fair-value.ts";

function player(position, points, index, games = 8) {
  const x = points / 100;
  const offset = 13.6 + position * 0.16;
  const value = Math.round(Math.exp(offset + 2.2 * x - 0.35 * x ** 2 + 0.04 * x ** 3));
  return {
    playerId: `${position}-${index}`,
    name: `Spieler ${position}-${index}`,
    firstName: null,
    position,
    marketValue: value,
    averagePoints: points,
    totalPoints: points * games,
    status: 0,
    ownerId: "manager",
    ownerName: "Manager",
    ownerIsSelf: false,
    onMarket: false,
  };
}

test("fits a monotonic position-aware fair-value curve", () => {
  const players = [];
  for (let position = 1; position <= 4; position += 1) {
    for (let index = 0; index < 10; index += 1) {
      players.push(player(position, 45 + index * 12, index));
    }
  }

  const model = buildFairValueModel(players);
  assert.ok(model);
  assert.equal(model.players.length, 40);
  assert.equal(model.minGames, 6);
  assert.equal(Object.keys(model.curves).length, 4);
  for (const curve of Object.values(model.curves)) {
    for (let index = 1; index < curve.length; index += 1) {
      assert.ok(curve[index].value >= curve[index - 1].value);
    }
  }
});

test("excludes rotation players from the fitted cohort", () => {
  const regulars = Array.from({ length: 32 }, (_, index) => player((index % 4) + 1, 55 + index * 3, index));
  const rotation = player(3, 120, 99, 2);
  const model = buildFairValueModel([...regulars, rotation]);

  assert.ok(model);
  assert.equal(model.players.some((entry) => entry.playerId === rotation.playerId), false);
});

test("does not publish a curve for an undersized cohort", () => {
  assert.equal(buildFairValueModel(Array.from({ length: 20 }, (_, index) => player((index % 4) + 1, 60 + index, index))), null);
});

test("Mein Kader uses squad membership for rated players, including own listings", () => {
  const players = Array.from({ length: 40 }, (_, i) => player(i % 4 + 1, 50 + i * 3, i));
  const [own, listed, injured, other] = players;
  listed.onMarket = true;
  injured.status = 2;
  other.ownerIsSelf = true;
  const model = buildFairValueModel(players);
  assert.ok(model);
  const filters = {
    scope: "mine", position: 0, fitOnly: true, rating: "all",
    ownPlayerIds: new Set([own.playerId, listed.playerId, injured.playerId]),
  };
  const ids = (overrides = {}) => filterFairValuePlayers(model.players, { ...filters, ...overrides })
    .map((entry) => entry.playerId).sort();
  assert.deepEqual(ids(), [own.playerId, listed.playerId].sort());
  assert.deepEqual(ids({ fitOnly: false }), [...filters.ownPlayerIds].sort());
  assert.deepEqual(ids({ position: listed.position }), [listed.playerId]);
  assert.deepEqual(ids({ ownPlayerIds: new Set() }), []);
  assert.deepEqual(ids({ scope: "market" }), [listed.playerId]);
  assert.equal(ids({ scope: "all" }).length, 39);
});

test("rates single players with the same model as the fair-value page", () => {
  const regulars = Array.from({ length: 40 }, (_, index) => player((index % 4) + 1, 50 + index * 3, index));
  const model = buildFairValueModel(regulars);
  const rated = model.players[0];
  const same = estimateFairValue(model, rated);
  assert.deepEqual([same.fairValue, same.gap, same.rating, same.reliable], [rated.fairValue, rated.gap, rated.rating, true]);

  const cheap = estimateFairValue(model, { ...rated, marketValue: rated.fairValue / 2 });
  assert.equal(cheap.rating, "cheap");
  assert.ok(Math.abs(cheap.gap + 0.5) < 0.001);
  assert.equal(estimateFairValue(model, { ...rated, totalPoints: rated.averagePoints }).reliable, false);
  assert.equal(estimateFairValue(model, { ...rated, averagePoints: null }), null);
  assert.equal(estimateFairValue(null, rated), null);
});
