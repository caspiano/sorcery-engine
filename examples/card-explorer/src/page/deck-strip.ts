import type { Card } from "../data/types";
import { deckParts } from "../search/decklist";
import { cardOf } from "./catalogue";
import { create } from "./dom";
import { state } from "./state";

/*
 * The whole deck on one line: a mark for each of its 101 cards, in the colours of their elements.
 * Empty marks are cards still to choose.
 */

const elements = ["air", "earth", "fire", "water"];
const elementsOf = (card: Card) => elements.filter((element) => card.thresholds[element]);

export function renderStrip(target: HTMLElement) {
  const main = cardsIn(state.picks);
  const parts = [
    ...deckParts.map(({ title, size, holds }) => ({ title, size, cards: main.filter(holds) })),
    { title: "Collection", size: 10, cards: cardsIn(state.collection) },
  ];
  target.replaceChildren(
    ...parts.map(({ size, cards }) => {
      const length = Math.max(size, cards.length);
      const part = create("span");
      part.style.flexGrow = String(length);
      part.append(...Array.from({ length }, (_, index) => createMark(cards[index])));
      return part;
    }),
  );
  const counts = parts.map(({ title, size, cards }) => `${title} ${cards.length} of ${size}`);
  target.title = counts.join(" · ");
  target.setAttribute("aria-label", counts.join(", "));
}

/** One entry for each copy, by element and then by cost. */
function cardsIn(copies: Map<string, number>): Card[] {
  const order = (card: Card) => elementsOf(card).join() || "none";
  return [...copies]
    .map(([name, count]) => ({ card: cardOf(name), count }))
    .sort(
      (a, b) =>
        order(a.card).localeCompare(order(b.card)) || (a.card.cost ?? 0) - (b.card.cost ?? 0),
    )
    .flatMap(({ card, count }) => Array<Card>(count).fill(card));
}

/** A card of several elements has a band of each. */
function createMark(card?: Card) {
  const mark = create("i");
  if (!card) return mark;
  const colours = elementsOf(card).map((element) => `var(--${element})`);
  if (!colours.length) colours.push("var(--muted)");
  const bands = colours.map((colour, index) => {
    const [from, to] = [index, index + 1].map((edge) => `${(100 * edge) / colours.length}%`);
    return `${colour} ${from} ${to}`;
  });
  mark.style.background = `linear-gradient(${bands.join(", ")})`;
  return mark;
}
