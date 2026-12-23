import test from "node:test";
import assert from "node:assert/strict";
import { berlinDateOnly, dateOnlyToUtcMs } from "../src/lib/date-only.ts";
import { isEfficient, withDailyChange } from "../src/features/market/market-signals.ts";

const day = (ago) => new Date(dateOnlyToUtcMs(berlinDateOnly()) - ago * 86_400_000).toISOString().slice(0, 10);
const history = (...rows) => rows.map(([ago, value]) => ({ date: day(ago), value }));

test("fills a missing daily change from the stored values", () => {
  const entry = { marketValueChange24h: null };
  assert.equal(withDailyChange(entry, history([0, 120], [1, 100])).marketValueChange24h, 20);
  assert.equal(withDailyChange({ marketValueChange24h: 0 }, history([0, 90], [1, 100])).marketValueChange24h, -10);
});

test("keeps a reported change and ignores old history", () => {
  assert.equal(withDailyChange({ marketValueChange24h: 7 }, history([0, 120], [1, 100])).marketValueChange24h, 7);
  assert.equal(withDailyChange({ marketValueChange24h: null }, history([9, 120], [10, 100])).marketValueChange24h, null);
});

test("efficient players need points and a fair price", () => {
  assert.equal(isEfficient({ averagePoints: 80, marketValue: 10_000_000 }), true);
  assert.equal(isEfficient({ averagePoints: 80, marketValue: 20_000_000 }), false);
  assert.equal(isEfficient({ averagePoints: null, marketValue: 1_000_000 }), false);
});
