/**
 * Reads a whole-euro amount typed by the user. Thousands separators, a euro sign
 * and a trailing ",00" are accepted. Everything ambiguous ("10,50", "1.5") returns
 * null, so a typo can never turn into a much higher bid.
 */
export function parseEuroInput(value: string): number | null {
  const compact = value.replace(/[\s€]/g, "").replace(/,(0{1,2}|-)?$/, "");
  if (!/^(\d+|\d{1,3}(\.\d{3})+)$/.test(compact)) return null;
  const amount = Number(compact.replace(/\./g, ""));
  return Number.isSafeInteger(amount) ? amount : null;
}

/** "14.520.000" for an input field, empty without an amount. */
export function formatEuroInput(value: number | null | undefined): string {
  return value == null ? "" : groupDigits(String(Math.trunc(value)));
}

/**
 * Regroups the thousands separators after a single typed or deleted character.
 * Pasted text is only regrouped if it is an unambiguous amount; otherwise
 * "1500000.00" would silently become a hundred times as much.
 */
export function groupWhileTyping(next: string, previous: string): string {
  const singleEdit = Math.abs(next.length - previous.length) <= 1;
  if (singleEdit && /^[\d.]*$/.test(next)) return groupDigits(next.replace(/\./g, ""));
  return formatEuroInput(parseEuroInput(next)) || next;
}

/** Caret position that leaves the given number of digits to its right. */
export function caretAfterDigits(text: string, digitsAfter: number): number {
  let position = text.length;
  for (let remaining = digitsAfter; remaining > 0 && position > 0;) {
    position -= 1;
    if (/\d/.test(text[position])) remaining -= 1;
  }
  // In front of a separator the next backspace removes a digit, not the dot.
  return text[position - 1] === "." ? position - 1 : position;
}

function groupDigits(digits: string): string {
  return digits.replace(/^0+(?=\d)/, "").replace(/\B(?=(\d{3})+$)/g, ".");
}
