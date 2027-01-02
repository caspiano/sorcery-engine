import { capitalise } from "../data/names";
import type { Card } from "../data/types";
import type { DeckCards, Pile } from "./zones";

/*
 * What a Constructed deck may hold. This follows `DeckRules` in the engine's `src/deck.rs`, which
 * also names the cards with a rule of their own.
 */

/** A rule that a card changes: an Avatar for the whole deck, another card for itself. */
export type DeckRule =
  | "sites_in_spellbook"
  | "requires_unique_pairs"
  | "requires_unique_atlas"
  | "distinct_marks"
  | "marked"
  | "unlimited_copies";

const copiesByRarity: Record<string, number> = { Ordinary: 4, Exceptional: 3, Elite: 2, Unique: 1 };
export const collectionSize = 10;

type FindCard = (name: string) => Card;

interface Limit {
  count: number;
  most: number;
  text: string;
}

/** Why a deck cannot take one more copy of a card, if it cannot. */
export function whyNotAdd(card: Card, pile: Pile, deck: DeckCards, find: FindCard) {
  const copies = new Map(deck[pile]).set(card.name, (deck[pile].get(card.name) ?? 0) + 1);
  const after = { ...deck, [pile]: copies };
  const limits = [...limitsOf(card, after, find)];
  if (pile === "collection") limits.push(collectionLimit(after));
  else if (card.type === "Avatar") limits.push(avatarLimit(after, find));
  return limits.find(isBroken)?.text;
}

/** Every limit that a deck is over, such as one that was imported. */
export function problemsOf(deck: DeckCards, find: FindCard): string[] {
  const names = new Set([...deck.picks.keys(), ...deck.collection.keys()]);
  const ofCards = [...names].flatMap((name) =>
    limitsOf(find(name), deck, find)
      .filter(isBroken)
      .map(({ count, text }) => `${name}: ${count}, ${text.toLowerCase()}`),
  );
  const ofPiles = [avatarLimit(deck, find), collectionLimit(deck)].filter(isBroken);
  return [...ofPiles.map(({ text }) => text), ...ofCards];
}

const isBroken = ({ count, most }: Limit) => count > most;
const sum = (counts: Iterable<number>) => [...counts].reduce((total, count) => total + count, 0);

const collectionLimit = ({ collection }: DeckCards): Limit => ({
  count: sum(collection.values()),
  most: collectionSize,
  text: `Up to ${collectionSize} cards in the Collection`,
});

const avatarsIn = ({ picks }: DeckCards, find: FindCard) =>
  [...picks].filter(([name]) => find(name).type === "Avatar");

const avatarLimit = (deck: DeckCards, find: FindCard): Limit => ({
  count: sum(avatarsIn(deck, find).map(([, count]) => count)),
  most: 1,
  text: "One Avatar",
});

/** The limits on the copies of one card. */
function limitsOf(card: Card, deck: DeckCards, find: FindCard): Limit[] {
  const [avatar, ...others] = avatarsIn(deck, find);
  const rules = avatar && !others.length ? find(avatar[0]).deckRules : [];
  const isAvatar = card.type === "Avatar";
  const isInAtlas = card.type === "Site" && !rules.includes("sites_in_spellbook");
  // An Avatar counts as Unique in the Collection, and the one that is played is not counted.
  const rarity = isAvatar ? "Unique" : (card.rarity ?? "Ordinary");
  const main = isAvatar ? 0 : (deck.picks.get(card.name) ?? 0);
  const beside = deck.collection.get(card.name) ?? 0;
  const most = copiesByRarity[rarity];
  const usual = `up to ${most} of ${/^[AEIOU](?!ni)/.test(rarity) ? "an" : "a"} ${rarity} card`;

  const limits: Limit[] = [];
  if (rules.includes("requires_unique_pairs")) {
    const isUnique = card.rarity === "Unique";
    const text = isUnique
      ? `${avatar[0]} takes 2 of each Unique`
      : `${avatar[0]} takes only Uniques`;
    limits.push({ count: main, most: isUnique ? 2 : 0, text });
    const isTaken = isUnique && main > 0;
    limits.push({
      count: beside,
      most: isTaken ? 0 : most,
      text: isTaken ? `${avatar[0]} already has this Unique in the deck` : usual,
    });
  } else if (!(rules.includes("distinct_marks") && card.deckRules.includes("marked"))) {
    const isFree = card.deckRules.includes("unlimited_copies") && !isInAtlas;
    limits.push({ count: (isFree ? 0 : main) + beside, most, text: usual });
  }
  if (isInAtlas && rules.includes("requires_unique_atlas")) {
    limits.push({ count: main, most: 1, text: `${avatar[0]} takes 1 of each site` });
  }
  return limits.map((limit) => ({ ...limit, text: capitalise(limit.text) }));
}
