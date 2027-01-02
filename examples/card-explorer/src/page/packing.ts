import { create } from "./dom";
import { state } from "./state";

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

const isPacked = (name: string) => packed.get(name) === state.picks.get(name);

export const packedCopies = () =>
  [...state.picks].reduce((total, [name, count]) => total + (isPacked(name) ? count : 0), 0);

/** One card to tick off, with all its copies. */
export function createPackLine(name: string, onChange: () => void) {
  const check = create("input");
  check.type = "checkbox";
  check.checked = isPacked(name);
  check.onchange = () => {
    if (check.checked) packed.set(name, state.picks.get(name)!);
    else packed.delete(name);
    savePacked();
    onChange();
  };
  const line = create("label", null, "pack");
  line.append(check, create("b", state.picks.get(name)), create("span", name));
  return line;
}
