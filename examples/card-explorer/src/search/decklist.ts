import type { Card } from "../data/types";

/** The parts of a deck, in the order a list gives them. */
export const deckParts: {
  title: string;
  /** How many cards a deck usually has here. */
  size: number;
  holds: (card: Card) => boolean;
}[] = [
  { title: "Avatar", size: 1, holds: (card) => card.type === "Avatar" },
  { title: "Atlas", size: 30, holds: (card) => card.type === "Site" },
  { title: "Spellbook", size: 60, holds: (card) => card.type !== "Avatar" && card.type !== "Site" },
];

/** Writes a deck list that the public deck builders read. */
export function formatDecklist(copies: Map<Card, number>, collection = new Map<Card, number>()) {
  const lines: string[] = [];
  const addPart = (title: string, cards: [Card, number][]) => {
    if (!cards.length) return;
    cards.sort(([a], [b]) => a.name.localeCompare(b.name));
    lines.push("# " + title, ...cards.map(([card, n]) => `${n} ${card.name}`), "");
  };
  for (const { title, holds } of deckParts) {
    addPart(
      title,
      [...copies].filter(([card]) => holds(card)),
    );
  }
  addPart("Collection", [...collection]);
  return lines.join("\n");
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
