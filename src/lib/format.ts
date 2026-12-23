/**
 * Shared German number, currency and date formatting.
 *
 * Every formatter accepts missing values and shows them as "—", so components
 * do not need their own null checks. Times are shown in the product time zone.
 */
type Maybe<T> = T | null | undefined;

export const NO_VALUE = "—";
const TIME_ZONE = "Europe/Berlin";
const currency = new Intl.NumberFormat("de-DE", { style: "currency", currency: "EUR", maximumFractionDigits: 0 });
const dateTime = dateFormatter({ day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
const kickoff = dateFormatter({ weekday: "short", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
const clockTime = dateFormatter({ hour: "2-digit", minute: "2-digit", second: "2-digit" });
const dayMonth = dateFormatter({ day: "2-digit", month: "2-digit" });
const shortDate = dateFormatter({ day: "2-digit", month: "2-digit", year: "2-digit" });

export function formatCurrency(value: Maybe<number>) {
  return value == null ? NO_VALUE : withMinusSign(currency.format(value));
}

export function formatSignedCurrency(value: Maybe<number>) {
  return value == null ? NO_VALUE : `${signOf(value)}${currency.format(Math.abs(value))}`;
}

/** "1,25 Mio. €", "340 Tsd. €" or "900 €". */
export function formatCompactCurrency(value: Maybe<number>) {
  return value == null ? NO_VALUE : `${formatCompact(value)} €`;
}

export function formatSignedCompactCurrency(value: Maybe<number>) {
  return value == null ? NO_VALUE : `${signOf(value)}${formatCompactCurrency(Math.abs(value))}`;
}

/** "1,25 Mio.", "340 Tsd." or "900". */
export function formatCompact(value: number) {
  const size = Math.abs(value);
  if (size >= 1_000_000) return `${formatUpTo(value / 1_000_000, 2)} Mio.`;
  if (size >= 1_000) return `${formatUpTo(value / 1_000, 0)} Tsd.`;
  return formatUpTo(value, 0);
}

/** Millions with exactly one decimal, for tight columns: "14,3 Mio.". */
export function formatMillions(value: number) {
  return `${formatNumber(value / 1_000_000, 1)} Mio.`;
}

export function formatNumber(value: Maybe<number>, digits = 0) {
  if (value == null) return NO_VALUE;
  return withMinusSign(value.toLocaleString("de-DE", { minimumFractionDigits: digits, maximumFractionDigits: digits }));
}

/** Percentage that is already scaled to 0–100, with an explicit sign. */
export function formatSignedPercent(value: Maybe<number>, digits = 1) {
  if (value == null || !Number.isFinite(value)) return NO_VALUE;
  return `${signOf(value)}${formatNumber(Math.abs(value), digits)} %`;
}

/** Hit rates arrive either as 0–1 or as 0–100. */
export function formatRate(value: Maybe<number>) {
  if (value == null || !Number.isFinite(value)) return NO_VALUE;
  return `${formatNumber(Math.abs(value) <= 1 ? value * 100 : value, 1)} %`;
}

export function formatPoints(value: Maybe<number>) {
  return value == null ? NO_VALUE : `${formatUpTo(value, 1)} P`;
}

export function formatSignedPoints(value: number) {
  return `${signOf(value)}${formatPoints(Math.abs(value))}`;
}

/** Remaining time such as "2T 4h", "3h 5m" or "12m". */
export function formatDuration(seconds: number) {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (hours >= 24) return `${Math.floor(hours / 24)}T ${hours % 24}h`;
  return hours > 0 ? `${hours}h ${minutes}m` : `${minutes}m`;
}

/** "22.12., 16:30" */
export function formatBerlinDateTime(value: number | Date) {
  return dateTime.format(typeof value === "number" ? new Date(value * 1000) : value);
}

/** "16:30:05" */
export function formatBerlinTime(unixSeconds: number) {
  return clockTime.format(new Date(unixSeconds * 1000));
}

/** "Fr., 09.01., 20:30" */
export function formatKickoff(value: string) {
  return formatParsedDate(kickoff, value, value);
}

/** "22.12." from an ISO date or timestamp. */
export function formatDayMonth(value: string) {
  return formatParsedDate(dayMonth, value, value.slice(0, 10));
}

/** "22.12.26" from an ISO date or timestamp. */
export function formatShortDate(value: Maybe<string>) {
  return value ? formatParsedDate(shortDate, value, value.slice(0, 10)) : NO_VALUE;
}

export type Tone = "positive" | "negative" | "neutral";

export function toneOf(value: Maybe<number>): Tone {
  if (!value) return "neutral";
  return value > 0 ? "positive" : "negative";
}

function signOf(value: number) {
  return value > 0 ? "+" : value < 0 ? "−" : "";
}

/** Same typographic minus everywhere, as wide as the plus sign. */
function withMinusSign(text: string) {
  return text.replace("-", "−");
}

function formatUpTo(value: number, digits: number) {
  return withMinusSign(value.toLocaleString("de-DE", { maximumFractionDigits: digits }));
}

function dateFormatter(options: Intl.DateTimeFormatOptions) {
  return new Intl.DateTimeFormat("de-DE", { timeZone: TIME_ZONE, ...options });
}

function formatParsedDate(formatter: Intl.DateTimeFormat, value: string, fallback: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? fallback : formatter.format(date);
}
