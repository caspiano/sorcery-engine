import type { Card } from "../data/types";

/** The parts of a deck, in the order a list gives them. */
export const deckParts: { title: string; holds: (card: Card) => boolean }[] = [
  { title: "Avatar", holds: (card) => card.type === "Avatar" },
  { title: "Atlas", holds: (card) => card.type === "Site" },
  { title: "Spellbook", holds: (card) => card.type !== "Avatar" && card.type !== "Site" },
];

/** Writes a deck list that the public deck builders read. */
export function formatDecklist(copies: Map<Card, number>): string {
  const lines: string[] = [];
  for (const { title, holds } of deckParts) {
    const found = [...copies]
      .filter(([card]) => holds(card))
      .sort(([a], [b]) => a.name.localeCompare(b.name));
    if (!found.length) continue;
    lines.push("# " + title, ...found.map(([card, n]) => `${n} ${card.name}`), "");
  }
  return lines.join("\n");
}

export function parseDecklist(text: string, find: (name: string) => Card | undefined) {
  const copies = new Map<Card, number>();
  const unknown: string[] = [];
  let skipped = 0;
  let outsideDeck = false;
  for (const line of text.split(/\r?\n/).map((line) => line.trim())) {
    const heading =
      /^#*\s*(main|avatar|atlas|spellbook|collection|reserve|sideboard|maybe(?:board)?)\s*(?:\(\d+\)|:)?$/i.exec(
        line,
      );
    if (heading) outsideDeck = /^(collection|reserve|sideboard|maybe)/i.test(heading[1]);
    if (!line || heading || line.startsWith("#")) continue;

    // Try the whole line first, since 13 Treasures of Britain starts with a number.
    const quantity = find(line) ? null : /^(\d+)\s*[x×]?\s+(.+)$/i.exec(line);
    const card = find(quantity ? quantity[2] : line);
    const count = quantity ? Number(quantity[1]) : 1;
    if (!card || count < 1) unknown.push(line);
    else if (outsideDeck) skipped += count;
    else copies.set(card, (copies.get(card) ?? 0) + count);
  }
  return { copies, unknown, skipped };
}

export interface CostCurve {
  /** One bar for every cost up to the highest, including the gaps. */
  bars: { cost: number; count: number }[];
  withoutCost: number;
}

export function costCurve(cards: { cost: number | null; count: number }[]): CostCurve {
  const counts = new Map<number, number>();
  let withoutCost = 0;
  for (const { cost, count } of cards) {
    if (cost == null) withoutCost += count;
    else counts.set(cost, (counts.get(cost) ?? 0) + count);
  }
  const highest = Math.max(-1, ...counts.keys());
  const bars = Array.from({ length: highest + 1 }, (_, cost) => ({
    cost,
    count: counts.get(cost) ?? 0,
  }));
  return { bars, withoutCost };
}
