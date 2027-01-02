import type { Card } from "../data/types";
import { type Pile, zonesOf } from "./zones";

/** Writes a deck list that the public deck builders read. */
export function formatDecklist(deck: Record<Pile, Map<Card, number>>): string {
  return zonesOf(deck.picks.keys())
    .flatMap(({ title, pile, holds }) => {
      const cards = [...deck[pile]]
        .filter(([card]) => holds(card))
        .sort(([a], [b]) => a.name.localeCompare(b.name));
      if (!cards.length) return [];
      return ["# " + title, ...cards.map(([card, count]) => `${count} ${card.name}`), ""];
    })
    .join("\n");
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
