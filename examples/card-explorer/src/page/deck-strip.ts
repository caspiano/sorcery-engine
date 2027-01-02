import type { Card } from "../data/types";
import { elements } from "../data/fields";
import { create } from "./dom";
import { setPreview } from "./card-preview";
import { isPacked, toPack } from "./packing";
import { cardsIn, type PickedCard, zonesInDeck } from "./picks";

/*
 * The whole deck at a glance: a mark for each of its 101 cards, in the colours of their elements.
 * Outlines are cards still to choose. While packing, a mark is faint until its card is packed.
 */

const elementsOf = (card: Card) =>
  elements.map((element) => element.toLowerCase()).filter((element) => card.thresholds[element]);

export function renderStrip(target: HTMLElement, { packing }: { packing: boolean }) {
  const zones = zonesInDeck().map((zone) => {
    const marks = cardsIn(zone)
      .sort(byElement)
      .flatMap((pick) => {
        const isLeft = packing && !isPacked(toPack(pick, zone.pile));
        return Array.from({ length: pick.count }, () => createMark(pick, isLeft));
      });
    return { ...zone, marks, text: `${zone.title} ${marks.length} of ${zone.size}` };
  });
  target.replaceChildren(
    ...zones.map(({ title, size, marks, text }) => {
      const length = Math.max(size, marks.length);
      const part = create("span");
      part.dataset.zone = title;
      part.style.setProperty("--cards", String(length));
      part.append(...marks);
      for (let left = length - marks.length; left > 0; left--) {
        const slot = create("i");
        slot.title = text;
        part.append(slot);
      }
      return part;
    }),
  );
  target.setAttribute("aria-label", zones.map(({ text }) => text).join(", "));
}

const orderOf = (card: Card) => elementsOf(card).join() || "none";
const byElement = ({ card: a }: PickedCard, { card: b }: PickedCard) =>
  orderOf(a).localeCompare(orderOf(b)) || (a.cost ?? 0) - (b.cost ?? 0);

/** A card of several elements has a band of each. */
function createMark({ card, count }: PickedCard, isLeft: boolean) {
  const mark = create("i", null, isLeft ? "card-mark left" : "card-mark");
  setPreview(mark, card, count);
  const colours = elementsOf(card).map((element) => `var(--${element})`);
  if (!colours.length) colours.push("var(--muted)");
  const bands = colours.map((colour, index) => {
    const [from, to] = [index, index + 1].map((edge) => `${(100 * edge) / colours.length}%`);
    return `${colour} ${from} ${to}`;
  });
  mark.style.background = `linear-gradient(${bands.join(", ")})`;
  return mark;
}
