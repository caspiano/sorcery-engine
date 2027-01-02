import { relationFields } from "../data/fields";
import { createMentionFinder } from "../data/mentions";
import { fold } from "../data/names";
import { abilityRowsOf, prepareCard } from "../data/prepare";
import type { PageData, RelatedData } from "../data/types";
import { createRelatedLookup } from "../related";
import { byId } from "./dom";

/* Everything the page knows. `build.ts` puts the data in a script element. */

const data = JSON.parse(byId("data").textContent!) as PageData;

export const { cards, related, meta } = data;

export const ownedKey = "card-explorer-owned";
/** Whether somebody told this browser which cards they own. */
export const knowsOwned = readOwnedCopies();

/** Gives each card its copies, before the search reads them. */
function readOwnedCopies(): boolean {
  let owned: Record<string, unknown> | null = null;
  try {
    owned = JSON.parse(localStorage.getItem(ownedKey) ?? "null");
  } catch {
    // Without storage the page does not know.
  }
  if (!owned) return false;
  for (const card of cards) card.owned = Number(owned[card.name]) || 0;
  return true;
}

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

export const mentionsIn = createMentionFinder(cards);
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
