import type { Row } from "../data/types";

/* What a deck needs on the table besides its own cards: tokens, and the sites that hide its traps. */

export interface Extra {
  name: string;
  /** One for each trap. Nobody can say how many tokens a game takes. */
  count: number | null;
  /** The cards that need it. */
  neededBy: string[];
}

export function createExtrasLookup(rows: Row[]) {
  const tokens = rows.filter(({ card }) => card.token).map(({ card }) => card.name);

  /** Finds what these cards need, by name to copies. Sites for traps come first. */
  return function extrasFor(copies: Map<string, number>): Extra[] {
    const extras = new Map<string, Extra>();
    const add = (name: string, card: string, count: number | null) => {
      const extra = extras.get(name) ?? { name, count, neededBy: [] };
      if (extras.has(name) && count !== null) extra.count! += count;
      extra.neededBy.push(card);
      extras.set(name, extra);
    };
    for (const row of rows) {
      const { name, disguise } = row.card;
      const count = copies.get(name);
      if (!count) continue;
      if (disguise) add(disguise, name, count);
      for (const token of tokens) {
        if (token !== name && makes(row, token)) add(token, name, null);
      }
    }
    return [...extras.values()].sort(
      (a, b) => Number(a.count === null) - Number(b.count === null) || a.name.localeCompare(b.name),
    );
  };
}

/** Whether the card can put this token in the realm. */
function makes({ card, abilities }: Row, token: string): boolean {
  const named = new RegExp(`\\b${token}s?\\b`);
  const terms = abilities.flatMap((ability) => ability.terms);
  // The engine names the token where an effect creates it. The source creates itself when it returns.
  const creates = terms.some(
    ({ writes, role, arg, condition }) =>
      writes &&
      role !== "Source" &&
      ["Create", "Replace"].includes(arg[1]) &&
      condition.some((text) => named.test(text)),
  );
  if (creates) return true;
  // A destroyed site leaves Rubble behind.
  if (token === "Rubble") return terms.some(({ does }) => does.includes("destroys sites"));
  // A knight with the keyword Lance enters with one.
  if (token.toLowerCase() in card.keywords) return true;
  // What stands before the arrow is a cost, such as "Sacrifice a Skeleton token".
  const effects = card.text.split("\n").map((line) => line.split("→").at(-1)!);
  return effects.some((effect) => new RegExp(`\\b${token} tokens?\\b`).test(effect));
}
