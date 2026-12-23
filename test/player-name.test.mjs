import test from "node:test";
import assert from "node:assert/strict";
import { fullPlayerName, lastNameOf } from "../src/lib/player-name.ts";
import { compareNullableNumbers, pointsPerMillion } from "../src/lib/numbers.ts";

test("does not repeat a first name that is part of the name", () => {
  assert.equal(lastNameOf("Tim Kleindienst", "Tim"), "Kleindienst");
  assert.equal(fullPlayerName("Tim Kleindienst", "Tim"), "Tim Kleindienst");
  assert.equal(fullPlayerName("Kleindienst", "Tim"), "Tim Kleindienst");
  assert.equal(fullPlayerName("Raphinha", "Raphinha"), "Raphinha");
  assert.equal(lastNameOf("Timber", "Tim"), "Timber");
});

test("sorts missing numbers first and avoids dividing by zero", () => {
  assert.deepEqual([3, null, 1].sort(compareNullableNumbers), [null, 1, 3]);
  assert.equal(pointsPerMillion(80, 10_000_000), 8);
  assert.equal(pointsPerMillion(80, 0), null);
});
