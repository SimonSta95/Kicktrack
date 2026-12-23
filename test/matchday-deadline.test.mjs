import test from "node:test";
import assert from "node:assert/strict";
import { nextMatchdayStart } from "../src/features/account/matchday-deadline.ts";

const starts = [
  { dayNumber: 15, kickoff: "2026-12-19T14:30:00Z" },
  { dayNumber: 16, kickoff: "2027-01-08T19:30:00Z" },
  { dayNumber: 17, kickoff: "2027-01-12T17:30:00Z" },
];

test("counts to the first kickoff after the winter break and in midweek", () => {
  const winter = nextMatchdayStart(starts, Date.parse("2026-12-23T19:30:00Z"));
  assert.equal(winter.dayNumber, 16);
  assert.equal(winter.seconds, 16 * 86_400);
  assert.equal(nextMatchdayStart(starts, Date.parse("2027-01-09T12:00:00Z")).dayNumber, 17);
});

test("has no deadline after the season or with unreadable times", () => {
  assert.equal(nextMatchdayStart(starts, Date.parse("2027-06-01T00:00:00Z")), null);
  assert.equal(nextMatchdayStart([{ dayNumber: 1, kickoff: "offen" }], 0), null);
});
