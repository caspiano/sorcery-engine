import type { Card } from "./types";

/* Other cards that the rules text of a card names, such as "Summon two Hellhounds". */

export interface Mention {
  /** The card it names. */
  name: string;
  /** The place in the text. */
  start: number;
  end: number;
}

export function createMentionFinder(cards: Card[]) {
  const byName = new Map(cards.map((card) => [card.name, card]));
  const wordsOf = (words: (card: Card) => string[]) =>
    new Set(cards.flatMap(words).map((word) => word.toLowerCase()));
  const subtypes = wordsOf((card) => card.subtypes);
  const keywords = wordsOf((card) => Object.keys(card.keywords));
  // Longer names first, so that Treasure Map is not Treasure.
  const names = [...byName.keys()].sort((a, b) => b.length - a.length).map(escape);
  const pattern = new RegExp(`(?<![\\w'’-])(${names.join("|")})(s?)(?![\\w'’-])`, "g");

  /** Finds the cards that a line of this card's text names. */
  return function mentionsIn(card: Card, line: string): Mention[] {
    return [...line.matchAll(pattern)].flatMap(({ 0: found, 1: name, index }) => {
      const isItself = name === card.name || (found !== name && card.name.includes(found));
      if (isItself || !isName(name, line.slice(0, index), line.slice(index + found.length)))
        return [];
      return [{ name, start: index, end: index + found.length }];
    });
  };

  /** Some names are also words of the game: a keyword, a subtype or an instruction. */
  function isName(name: string, before: string, after: string): boolean {
    if (after.startsWith(" token")) return true;
    if (subtypes.has(name.toLowerCase())) return false;
    // A token can have the name of the keyword that brings it, such as Lance.
    if (byName.get(name)!.token) return true;
    if (keywords.has(name.toLowerCase())) return false;
    // "Freeze nearby enemies" says what to do, and only a sentence can start with that.
    const startsSentence = /(^|[.:→)]\s*)$/.test(before);
    return name.includes(" ") || !startsSentence;
  }
}

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
