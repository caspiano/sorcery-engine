import type { Card } from "../data/types";
import { elements } from "../data/fields";
import { create } from "./dom";
import { cardsIn, type PickedCard, zonesInDeck } from "./picks";

/*
 * The whole deck at a glance: a mark for each of its 101 cards, in the colours of their elements.
 * Empty marks are cards still to choose.
 */

const elementsOf = (card: Card) =>
  elements.map((element) => element.toLowerCase()).filter((element) => card.thresholds[element]);

export function renderStrip(target: HTMLElement) {
  const zones = zonesInDeck().map((zone) => ({ ...zone, cards: inOrder(cardsIn(zone)) }));
  target.replaceChildren(
    ...zones.map(({ title, size, cards }) => {
      const length = Math.max(size, cards.length);
      const part = create("span");
      part.dataset.zone = title;
      part.style.setProperty("--cards", String(length));
      part.append(...Array.from({ length }, (_, index) => createMark(cards[index])));
      return part;
    }),
  );
  const counts = zones.map(({ title, size, cards }) => `${title} ${cards.length} of ${size}`);
  target.title = counts.join(" · ");
  target.setAttribute("aria-label", counts.join(", "));
}

/** One entry for each copy, by element and then by cost. */
function inOrder(cards: PickedCard[]): Card[] {
  const order = (card: Card) => elementsOf(card).join() || "none";
  return cards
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
