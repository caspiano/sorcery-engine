/** Ignores case, accents and curly quotes. */
export const fold = (value: unknown) =>
  String(value).normalize("NFD").replace(/\p{M}/gu, "").replace(/’/g, "'").toLowerCase();

/** `DeckOrder` and `deck_order` become `Deck Order` and `deck order`. */
export const spaced = (value: unknown) =>
  String(value)
    .replaceAll("_", " ")
    .replace(/([a-z])([A-Z])/g, "$1 $2");

export const capitalise = (text: string) => text[0].toUpperCase() + text.slice(1);

/**
 * The names somebody may mean: that exact name, names that start that way, names with a word that
 * starts that way, then the closest spelling. Both arguments are folded.
 */
export function closestNames(value: string, names: string[]): string[] {
  if (names.includes(value)) return [value];
  const starting = names.filter((name) => name.startsWith(value));
  if (starting.length) return starting;
  const containing = names.filter((name) => name.includes(" " + value));
  if (containing.length || value.length < 5) return containing;

  // A half-typed name is compared with the start of each word. One slip for every five letters is forgiven.
  let fewestSlips = Math.floor(value.length / 5);
  let closest: string[] = [];
  for (const name of names) {
    for (const { index } of (" " + name).matchAll(/ /g)) {
      const slips = spellingSlips(value, name.slice(index));
      if (slips < fewestSlips) {
        fewestSlips = slips;
        closest = [];
      }
      if (slips === fewestSlips && !closest.includes(name)) closest.push(name);
    }
  }
  return closest;
}

/** Letters to change, add, drop or swap to turn `typed` into the start of `name`. */
export function spellingSlips(typed: string, name: string): number {
  let beforeLast: number[] = [];
  let last = Array.from({ length: name.length + 1 }, (_, column) => column);
  for (let i = 1; i <= typed.length; i++) {
    const row = [i];
    for (let j = 1; j <= name.length; j++) {
      const change = typed[i - 1] === name[j - 1] ? 0 : 1;
      row[j] = Math.min(last[j] + 1, row[j - 1] + 1, last[j - 1] + change);
      const swapped =
        i > 1 && j > 1 && typed[i - 1] === name[j - 2] && typed[i - 2] === name[j - 1];
      if (swapped) row[j] = Math.min(row[j], beforeLast[j - 2] + 1);
    }
    beforeLast = last;
    last = row;
  }
  return Math.min(...last);
}
