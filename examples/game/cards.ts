import { cardByName } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import type { Card } from "./agents";
import { readFileSync } from "node:fs";

export const catalogue: Card[] = JSON.parse(
  readFileSync(new URL("../../cards/catalogue.json", import.meta.url), "utf8"),
);

// IDs belong to the loaded build. Resolve them after WASM initialization.
const cards = new Map<number, Card>();
export function cardsById() {
  if (!cards.size) {
    for (const card of catalogue) {
      const id = cardByName(card.name);
      if (id != null) cards.set(id, card);
    }
  }
  return cards;
}
