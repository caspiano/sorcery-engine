import type { Card } from "../data/types";
import { collectionSize } from "./rules";

/* Where the cards of a deck go. Everything that shows or writes a deck walks these zones. */

/** Card name to copies. */
export type Copies = Map<string, number>;

/** The deck itself, and the Collection of cards beside it that some cards can bring in. */
export interface DeckCards {
  picks: Copies;
  collection: Copies;
}
export type Pile = keyof DeckCards;

export interface Zone {
  title: string;
  /** The fewest cards a deck has here, or the most in the Collection. */
  size: number;
  pile: Pile;
  /** Which cards of the pile are in this zone. */
  holds: (card: Card) => boolean;
}

const isAvatar = (card: Card) => card.type === "Avatar";
const isSite = (card: Card) => card.type === "Site";

/** The zones of a deck with these cards, in the order a list gives them. */
export function zonesOf(cards: Iterable<Card>): Zone[] {
  const hasAtlas = ![...cards].some((card) => card.deckRules.includes("sites_in_spellbook"));
  const inSpellbook = (card: Card) => !isAvatar(card) && !(hasAtlas && isSite(card));
  return [
    { title: "Avatar", size: 1, pile: "picks", holds: isAvatar },
    ...(hasAtlas ? [{ title: "Atlas", size: 30, pile: "picks", holds: isSite } as const] : []),
    { title: "Spellbook", size: 60, pile: "picks", holds: inSpellbook },
    { title: "Collection", size: collectionSize, pile: "collection", holds: () => true },
  ];
}
