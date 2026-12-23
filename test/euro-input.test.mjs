import test from "node:test";
import assert from "node:assert/strict";
import { caretAfterDigits, formatEuroInput, groupWhileTyping, parseEuroInput } from "../src/lib/euro-input.ts";

test("reads whole euro amounts with German separators", () => {
  for (const input of ["1500000", "1.500.000", "1.500.000 €", " 1 500 000 ", "1.500.000,00", "1500000,-"]) {
    assert.equal(parseEuroInput(input), 1_500_000, input);
  }
  assert.equal(parseEuroInput("0"), 0);
});

test("rejects ambiguous amounts instead of guessing", () => {
  for (const input of ["", "10,50", "1.5", "1.5000", "12.34.567", "-5", "1,5 Mio", "1e6", "99999999999999999999"]) {
    assert.equal(parseEuroInput(input), null, input);
  }
});

test("shows thousands separators while typing", () => {
  let text = "";
  for (const digit of "14520000") text = groupWhileTyping(text + digit, text);
  assert.equal(text, "14.520.000");
  assert.equal(groupWhileTyping("14.520.00", "14.520.000"), "1.452.000");
  assert.equal(groupWhileTyping("", "1"), "");
  assert.equal(formatEuroInput(null), "");
});

test("regroups pasted text only if the amount is clear", () => {
  assert.equal(groupWhileTyping("1500000", ""), "1.500.000");
  assert.equal(groupWhileTyping("1.500.000,00 €", ""), "1.500.000");
  assert.equal(groupWhileTyping("1500000.00", ""), "1500000.00");
  assert.equal(groupWhileTyping("1,5 Mio", ""), "1,5 Mio");
});

test("keeps the caret at its digit", () => {
  assert.equal(caretAfterDigits("14.520.000", 0), 10);
  assert.equal(caretAfterDigits("14.520.000", 5), 4);
  assert.equal(caretAfterDigits("1.500", 3), 1);
});
