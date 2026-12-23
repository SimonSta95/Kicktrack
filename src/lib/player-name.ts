/** Kickbase sometimes repeats the first name inside the last-name field. */
export function lastNameOf(name: string, firstName: string | null) {
  const full = name.trim();
  const first = firstName?.trim();
  if (!first) return full;
  const prefix = `${first.toLocaleLowerCase("de-DE")} `;
  return full.toLocaleLowerCase("de-DE").startsWith(prefix) ? full.slice(first.length).trimStart() : full;
}

export function fullPlayerName(name: string, firstName: string | null) {
  const last = lastNameOf(name, firstName);
  const first = firstName?.trim();
  return !first || last.localeCompare(first, "de-DE", { sensitivity: "base" }) === 0 ? last : `${first} ${last}`;
}
