import { relationFields } from "../data/fields";
import { fold } from "../data/names";
import { abilityRowsOf, prepareCard } from "../data/prepare";
import type { PageData, RelatedData } from "../data/types";
import { createRelatedLookup } from "../related";
import { byId } from "./dom";

/* Everything the page knows. `build.ts` puts the data in a script element. */

const data = JSON.parse(byId("data").textContent!) as PageData;

export const { cards, related, meta } = data;
export const knowsOwned = !!meta.collection;

export const cardRows = cards
  .map(prepareCard)
  .sort((a, b) => a.card.name.localeCompare(b.card.name));
export const abilityRows = cardRows.flatMap(abilityRowsOf);

const rowsByName = new Map(cardRows.map((row) => [row.card.name, row]));
const cardsByKey = new Map(cards.map((card) => [fold(card.name), card]));

export const hasCard = (name: string) => rowsByName.has(name);
export const rowOf = (name: string) => rowsByName.get(name)!;
export const cardOf = (name: string) => rowOf(name).card;

/** Finds a card by a name somebody typed. Case and accents don't matter. */
export const findCard = (name: string) => cardsByKey.get(fold(name));
export const foldedNames = [...cardsByKey.keys()];

export const relatedCards = createRelatedLookup(related, cardRows);

/** The relation fields that have data in this copy. The engine alone is enough for two of them. */
export const offeredRelations = ["with", "similar", "purpose", "counters", "interacts"].filter(
  (field) => relationFields.includes(field) && hasDataFor(field),
);

function hasDataFor(field: string): boolean {
  if (field === "interacts" || field === "purpose") return true;
  const key = field === "counters" ? "duels" : field;
  return !!related[key as keyof RelatedData];
}
