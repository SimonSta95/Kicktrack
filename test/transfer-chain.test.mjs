import test from "node:test";
import assert from "node:assert/strict";
import { buildTransferChain } from "../src/features/player-detail/transfer-chain.ts";

const transfer = (managerId, managerName, date) => ({ managerId, managerName, date, price: 1, transferType: 2 });
const steps = (transfers) => buildTransferChain(transfers).map(({ from, to }) => [from, to]);

test("takes the previous owner from the transfer before and reads a missing manager as Kickbase", () => {
  assert.deepEqual(steps([
    transfer("2", "Ben", "2026-11-20"),
    transfer(null, null, "2026-11-10"),
    transfer("1", "Anna", "2026-09-01"),
  ]), [["Kickbase", "Ben"], ["Anna", "Kickbase"], [null, "Anna"]]);
});

test("does not invent a previous owner when a transfer is missing in between", () => {
  assert.deepEqual(steps([transfer("1", "Anna", "2026-11-20"), transfer("1", "Anna", "2026-09-01")]), [[null, "Anna"], [null, "Anna"]]);
  assert.deepEqual(steps([transfer("7", null, "2026-11-20")]), [[null, "Unbekannter Manager"]]);
});
