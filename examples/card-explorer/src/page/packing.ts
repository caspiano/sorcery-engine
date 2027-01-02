import type { Pile } from "../deck/zones";
import { create } from "./dom";
import type { PickedCard } from "./picks";

/* Ticks for the cards that are already packed. Kept in this browser, like the deck. */

const storageKey = "card-explorer-packed";
/** Card name to the copies that were packed. If the deck then needs more, the tick goes away. */
let packed = new Map<string, number>();

export function readPacked() {
  try {
    packed = new Map(Object.entries(JSON.parse(localStorage.getItem(storageKey) ?? "{}")));
  } catch {
    packed = new Map();
  }
}

function savePacked() {
  try {
    localStorage.setItem(storageKey, JSON.stringify(Object.fromEntries(packed)));
  } catch {
    // The ticks then last until the page is closed.
  }
}

export function clearPacked() {
  packed.clear();
  savePacked();
}

/** A card in one pile, and its copies there. Zero stands for "a few", as for tokens. */
export interface ToPack {
  name: string;
  count: number;
  pile: Pile | "extras";
}

export const toPack = ({ card, count }: PickedCard, pile: Pile): ToPack => ({
  name: card.name,
  count,
  pile,
});

/** The deck itself goes by plain names, as it did before there were other piles. */
const keyOf = ({ name, pile }: ToPack) => (pile === "picks" ? name : `${pile}: ${name}`);
export const isPacked = (item: ToPack) => packed.get(keyOf(item)) === item.count;

export const packedCopies = (items: ToPack[]) =>
  items.reduce((total, item) => total + (isPacked(item) ? item.count : 0), 0);

/** Ticks off a card with all its copies. */
export function createTick(item: ToPack, onChange: () => void) {
  const check = create("input");
  check.type = "checkbox";
  check.id = `packed-${keyOf(item)}`;
  check.checked = isPacked(item);
  check.setAttribute("aria-label", `${item.name} is packed`);
  check.onchange = () => {
    if (check.checked) packed.set(keyOf(item), item.count);
    else packed.delete(keyOf(item));
    savePacked();
    onChange();
  };
  const tick = create("span", null, "tick");
  tick.append(create("output", item.count || null), check);
  return tick;
}
