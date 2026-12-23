import test from "node:test";
import assert from "node:assert/strict";
import {
  formatBerlinDateTime, formatCompactCurrency, formatCurrency, formatDuration, formatKickoff,
  formatNumber, formatRate, formatShortDate, formatSignedCompactCurrency, formatSignedPercent, toneOf,
} from "../src/lib/format.ts";

const plain = (text) => text.replace(/[\u00a0\u202f]/g, " ");

test("formats amounts with one minus sign and shows missing values as a dash", () => {
  assert.equal(plain(formatCurrency(-1_234_567)), "−1.234.567 €");
  assert.equal(formatCurrency(null), "—");
  assert.equal(formatCompactCurrency(1_250_000), "1,25 Mio. €");
  assert.equal(formatCompactCurrency(-340_400), "−340 Tsd. €");
  assert.equal(formatSignedCompactCurrency(900), "+900 €");
  assert.equal(formatNumber(-1.25, 1).startsWith("−1,"), true);
});

test("adds a sign to percentages and scales hit rates", () => {
  assert.equal(formatSignedPercent(12.34), "+12,3 %");
  assert.equal(formatSignedPercent(0), "0,0 %");
  assert.equal(formatSignedPercent(Number.NaN), "—");
  assert.equal(formatRate(0.5), "50,0 %");
  assert.equal(formatRate(50), "50,0 %");
  assert.equal(toneOf(-1), "negative");
  assert.equal(toneOf(null), "neutral");
});

test("shows times in Berlin whatever the computer is set to", () => {
  assert.equal(formatBerlinDateTime(new Date("2026-07-01T22:30:00Z")), "02.07., 00:30");
  assert.match(formatKickoff("2027-01-09T19:30:00Z"), /09\.01\., 20:30$/);
  assert.equal(formatShortDate("2026-12-22"), "22.12.26");
  assert.equal(formatKickoff("unbekannt"), "unbekannt");
});

test("shortens durations", () => {
  assert.equal(formatDuration(59 * 60), "59m");
  assert.equal(formatDuration(3 * 3600 + 300), "3h 5m");
  assert.equal(formatDuration(52 * 3600), "2T 4h");
});
