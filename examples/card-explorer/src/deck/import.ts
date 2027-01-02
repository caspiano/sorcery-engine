import type { Card } from "../data/types";
import { plainName, readCsv } from "./csv";

/* Reads a deck from what people copy or export: a list, CSV or JSON. */

export interface Entry {
  name: string;
  count: number;
  /** The part of the deck it is in, if the format says so. */
  zone?: string;
  /** On a list of cards somebody wants, and so does not own. */
  isWanted?: boolean;
}

export interface ImportedDeck {
  name: string;
  picks: Map<Card, number>;
  collection: Map<Card, number>;
  /** Lines that name no card. */
  unknown: string[];
  /** Tokens and copies in a maybe list, which are not in the deck. */
  skipped: number;
}

export type FindCard = (name: string) => Card | undefined;

export function readDeck(text: string, find: FindCard): ImportedDeck {
  const { name, entries } = readEntries(text, find);
  const deck: ImportedDeck = {
    name,
    picks: new Map(),
    collection: new Map(),
    unknown: [],
    skipped: 0,
  };
  for (const entry of entries) {
    const { count, zone = "" } = entry;
    const card = cardIn(entry, find);
    if (!card) deck.unknown.push(`${count} ${entry.name}`);
    else if (card.token || /^(maybe|review)/i.test(zone.trim())) deck.skipped += count;
    else {
      // Exports also call the Collection a reserve or a sideboard.
      const isInCollection = /^(collection|reserve|side)/i.test(zone.trim());
      addCopies(isInCollection ? deck.collection : deck.picks, card, count);
    }
  }
  return deck;
}

/** The cards in an export of everything somebody owns. Each printing and each token counts. */
export function readOwned(text: string, find: FindCard) {
  const owned = new Map<Card, number>();
  const unknown: string[] = [];
  for (const entry of readEntries(text, find).entries) {
    if (entry.isWanted) continue;
    const card = cardIn(entry, find);
    if (card) addCopies(owned, card, entry.count);
    else unknown.push(`${entry.count} ${entry.name}`);
  }
  return { owned, unknown };
}

function readEntries(text: string, find: FindCard): { name: string; entries: Entry[] } {
  const source = text.replace(/^\uFEFF/, "").trim();
  const isJson = /^[[{]/.test(source) && !find(source);
  const { name, entries } = isJson
    ? readJson(source)
    : { name: "", entries: readCsv(source, find) ?? readList(source, find) };
  // A checklist also names the cards somebody has none of.
  return { name, entries: entries.filter(({ count }) => count !== 0) };
}

const cardIn = ({ name, count }: Entry, find: FindCard): Card | undefined =>
  Number.isSafeInteger(count) && count > 0 ? (find(name) ?? find(plainName(name))) : undefined;

const addCopies = (pile: Map<Card, number>, card: Card, count: number) =>
  pile.set(card, (pile.get(card) ?? 0) + count);

// Lists

const heading =
  /^[#[]*\s*(main|avatar|atlas|spellbook|collection|reserve|side(?:board)?|maybe(?:board)?|minions?|magics?|auras?|artifacts?|sites?)\]?\s*(?:\(\d+\)|\d+)?:?$/i;

/** One card on each line, such as `2 Bless`, `2x Bless` or `Bless x2`, under optional headings. */
function readList(text: string, find: FindCard): Entry[] {
  const entries: Entry[] = [];
  let zone = "";
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim().replace(/^[-*•]\s+/, "");
    if (!line || line.startsWith("//")) continue;
    // Try the whole line first, since 13 Treasures of Britain starts with a number.
    if (find(line)) {
      entries.push({ name: line, count: 1, zone });
      continue;
    }
    const title = heading.exec(line);
    if (title) zone = title[1];
    if (title || line.startsWith("#")) continue;
    const before = /^(\d+)\s*[x×]?\s+(.+)$/i.exec(line);
    const after = /^(.+?)\s+[x×]\s*(\d+)$/i.exec(line);
    if (before) entries.push({ name: before[2], count: Number(before[1]), zone });
    else if (after) entries.push({ name: after[1], count: Number(after[2]), zone });
    else entries.push({ name: line, count: 1, zone });
  }
  return entries;
}

// JSON

type Json = Record<string, unknown>;

const zones = [
  "avatar",
  "atlas",
  "spellbook",
  "main",
  "collection",
  "reserve",
  "sideboard",
  "maybe",
];
const isObject = (value: unknown): value is Json => typeof value === "object" && value !== null;

/**
 * A deck from sorcerytcg.com has a list of cards for each zone. Other exports have a map from name
 * to copies, or one list of lines that each name their zone.
 */
function readJson(text: string): { name: string; entries: Entry[] } {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Error("This looks like JSON, but it is incomplete or broken.");
  }
  if (Array.isArray(value) && !value.some((item) => isObject(item) && countOf(item) != null)) {
    if (value.length > 1)
      throw new Error(`This holds ${value.length} decks. Import one at a time.`);
    value = value[0];
  }
  if (Array.isArray(value)) return { name: "", entries: readCards(value) };
  if (!isObject(value)) throw new Error("This JSON holds no deck.");

  const deck = [value.deck, value.draft].find(isObject) ?? value;
  const entries = Array.isArray(deck.lines)
    ? readCards(deck.lines)
    : zones.flatMap((zone) => readCards(deck[zone], zone));
  if (!entries.length) throw new Error("This JSON holds no deck.");
  return { name: typeof deck.name === "string" ? deck.name : "", entries };
}

function readCards(cards: unknown, zone?: string): Entry[] {
  if (typeof cards === "string") return cards ? [{ name: cards, count: 1, zone }] : [];
  if (Array.isArray(cards)) {
    return cards.map((card) =>
      isObject(card)
        ? {
            name: nameOf(card),
            count: Number(countOf(card) ?? 1),
            zone: zone ?? (typeof card.zone === "string" ? card.zone : undefined),
          }
        : { name: String(card), count: 1, zone },
    );
  }
  if (!isObject(cards)) return [];
  return Object.entries(cards).map(([name, count]) => ({ name, count: Number(count), zone }));
}

const countOf = (card: Json) =>
  ["quantity", "count", "qty", "copies", "owned"]
    .map((name) => card[name])
    .find((count) => count != null);

/** The name is in the entry, or in the card that the entry holds. */
function nameOf(entry: Json): string {
  const card = isObject(entry.card) ? entry.card : entry;
  return String(card.name ?? card.cardName ?? entry.card ?? "");
}

// Links

/** The address that holds the data of a linked deck, or nothing if the text is not a link. */
export function deckAddress(text: string): string | undefined {
  const link = text.trim();
  if (!/^https?:\/\/\S+$/i.test(link)) return undefined;
  const { hostname, pathname } = new URL(link);
  const id = /^\/decks\/([a-z0-9]{20,32})(?:\/|$)/i.exec(pathname)?.[1];
  // Decks kept their ids when Curiosa moved to sorcerytcg.com.
  if (!id || !/^(www\.)?(sorcerytcg\.com|curiosa\.io)$/.test(hostname)) {
    throw new Error("Only links to decks on sorcerytcg.com work. Copy or export the list instead.");
  }
  return `https://api.sorcerytcg.com/api/decks/${id}`;
}
