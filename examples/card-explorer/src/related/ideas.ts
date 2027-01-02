import { capitalise, fold, spaced } from "../data/names";
import type { Card, Row, Term } from "../data/types";
import { nounFor, termLabel } from "../wording";
import type { RelatedCard, RelatedCards, Way } from "./types";

/*
 * Finds every card that touches an idea, such as Ward or the cemetery, and says how. The printed rules
 * decide which cards belong. The engine's terms say what they do with it. Any word works.
 */

/** How strongly a card is tied to an idea. Cards that act on it come first. */
export const cardTouch = { acts: 4, depends: 3, mentions: 2, has: 1, sideEffect: 0 };

interface IndexedTerm {
  op: string;
  role?: string;
  does: string[];
  condition: string[];
  /** Stems of what the term is about. */
  about: string[];
  /** The engine term. Effects from test games have none. */
  term?: Term;
}

/** What a card says about ideas. All text is reduced to stems. */
interface IndexedCard {
  card: Card;
  /** Ideas the card has printed, such as a keyword, and how to say so. */
  has: Map<string, string>;
  terms: IndexedTerm[];
  mechanics: string;
  topics: Set<string>;
  /** Kinds of card it can affect. */
  answers: string[];
  name: string;
  text: string;
  sentences: string[];
}

interface Idea {
  name: string;
  cards: Map<string, RelatedCard>;
  sideEffects: Map<string, RelatedCard>;
  waysByCard: Map<string, Way[]>;
}

/** One idea that a card touches, and how. */
export interface IdeaOfCard {
  name: string;
  ways: Way[];
}

export function createIdeas(rows: Row[], popularity: (name: string) => number) {
  const stemsOf = memoise(stemsIn);
  const cache = new Map<string, RelatedCards>();
  let index:
    { cards: IndexedCard[]; names: Map<string, string>; keywords: Set<string> } | undefined;
  const getIndex = () => (index ??= buildIndex());

  function buildIndex() {
    /** Stem to the name shown for the idea. The first one learned stays. */
    const names = new Map<string, string>();
    const keywords = new Set<string>();
    const learn = (name: string) => {
      if (!names.has(stemsOf(name))) names.set(stemsOf(name), name);
    };
    // Printed names come first, so they keep their capitals.
    for (const { card } of rows) {
      for (const keyword of Object.keys(card.keywords)) {
        if (/Count$|Element|Exclude/.test(keyword)) continue;
        learn(capitalise(keyword));
        keywords.add(stemsOf(keyword));
      }
      card.subtypes.forEach(learn);
    }
    ["Genesis", "Deathrite", "Death's Door"].forEach(learn);

    const cards = rows.map((row) => {
      const indexed = indexCard(row, keywords);
      for (const { term } of indexed.terms) {
        if (!term || !["Read", "Write", "Emit", "Listen", "Transfer"].includes(term.op)) continue;
        for (const subject of subjectsOf(term)) {
          const noun = nounFor(subject);
          const words = spaced(subject);
          learn(stemsOf(noun) === stemsOf(words) ? noun : words.toLowerCase());
        }
      }
      learn(row.card.type.toLowerCase());
      return indexed;
    });
    return { cards, names, keywords };
  }

  function indexCard({ card, abilities, seen }: Row, keywords: Set<string>): IndexedCard {
    const has = new Map<string, string>();
    for (const keyword of Object.keys(card.keywords)) {
      if (keywords.has(stemsOf(keyword))) has.set(stemsOf(keyword), "Has " + capitalise(keyword));
    }
    for (const subtype of card.subtypes) {
      const article = /^[aeiou]/i.test(subtype) ? "an" : "a";
      has.set(stemsOf(subtype), `Is ${article} ${subtype}`);
    }

    // Ability headings and lines that only list keywords say what a card has, not what it does.
    const withoutHeadings = card.text.replace(abilityHeading, (_, headings: string) => {
      for (const heading of headings.split(" & ")) has.set(stemsOf(heading), "Has " + heading);
      return "";
    });
    const listsKeywords = (line: string) =>
      line.split(",").every((part) => has.has(stemsOf(part.replace(/[+\d]/g, ""))));
    // A card that says its own name, such as Questing Beast, does not mention Beasts by it.
    const rules = withoutHeadings
      .split("\n")
      .filter((line) => !listsKeywords(line))
      .map((line) => line.replaceAll(card.name, ""));

    const terms: IndexedTerm[] = [
      ...abilities
        .filter((ability) => ability.hook !== "Keyword")
        .flatMap((ability) => ability.terms)
        .filter((term) => !term.payment)
        .map((term) => ({
          ...term,
          about: subjectsOf(term).map((subject) => stemsOf(spaced(subject))),
          term,
        })),
      ...seen
        .flatMap((group) => group.terms)
        .map(({ does }) => ({ op: "", does, condition: [], about: [] })),
    ];
    const named = terms.filter((term) => term.does.length);
    return {
      card,
      has,
      terms,
      mechanics: [...new Set(named.flatMap((term) => term.does.map(stemsOf)))].join(" | "),
      topics: new Set(named.flatMap((term) => term.about)),
      answers: card.hits.map(stemsOf),
      name: stemsOf(card.name),
      text: stemsOf(rules.join("\n")),
      sentences: rules.flatMap((line) => line.split(/(?<=[.!])\s+/)).map(stemsOf),
    };
  }

  /** Whether cards can have the idea, such as a minion type, so an effect can single them out. */
  const isOwned = memoise((key: string) => getIndex().cards.some((card) => card.has.has(key)));

  /** Whether the rules use the word. A card that only says its own name is not interacting with anything. */
  const isPrinted = (indexed: IndexedCard, key: string) =>
    indexed.name !== key && hasWords(indexed.text, key);

  function findIdea(words: string): Idea | null {
    const key = stemsOf(words);
    if (!key) return null;
    const { cards, names } = getIndex();
    const name = names.get(key) ?? words;
    const idea: Idea = { name, cards: new Map(), sideEffects: new Map(), waysByCard: new Map() };

    for (const indexed of cards) {
      const { ways, hasSideEffect } = waysOf(indexed, key, name);
      const card = indexed.card.name;
      if (ways.length) {
        const [first, ...others] = ways.slice(0, 3).map((way) => way.label);
        const reason = [first, ...others.map((text) => text[0].toLowerCase() + text.slice(1))];
        idea.cards.set(card, {
          score: ways[0].level * 1e5 + popularity(card),
          reason: reason.join(", ") + ".",
        });
        idea.waysByCard.set(card, ways);
      } else if (hasSideEffect) {
        idea.sideEffects.set(card, { score: popularity(card), reason: "Only as a side effect." });
      }
    }
    if (!idea.cards.size) return null;
    for (const card of idea.sideEffects.keys()) {
      idea.waysByCard.set(card, [{ label: "Side effect on " + name, level: cardTouch.sideEffect }]);
    }
    return idea;
  }

  /** Every way one card touches an idea, strongest first. */
  function waysOf(indexed: IndexedCard, key: string, name: string) {
    const { card, has, terms, answers } = indexed;
    const isKeyword = getIndex().keywords.has(key);
    const printed = isPrinted(indexed, key);
    const levels = new Map<string, number>();
    let hasSideEffect = false;

    for (const { op, role, does, condition, about, term } of terms) {
      const naming = does.filter((mechanic) => hasWords(stemsOf(mechanic), key));
      if (!about.includes(key) && !naming.length) continue;
      // A printed keyword sets itself up when the card arrives.
      if (!printed && has.has(key) && role === "Source") continue;

      if (does.length) {
        for (const mechanic of naming.length ? naming : does) {
          const label =
            mechanic === "restricts itself" ? "Limits its own " + name : capitalise(mechanic);
          levels.set(label, cardTouch.acts);
        }
      } else if (
        !printed ||
        // The engine's note names the idea when the effect only follows from a rule, such as a Ward
        // absorbing a hit.
        (op === "Write" && condition.some((note) => hasWords(stemsOf(note), key)))
      ) {
        hasSideEffect ||= op === "Write";
      } else if (term && (op === "Write" || op === "Transfer")) {
        levels.set(termLabel(term), cardTouch.acts);
      } else if (op === "Read" || op === "Listen") {
        levels.set("Depends on " + name, cardTouch.depends);
      }
    }

    // Removal is recorded by kind of card, such as artifacts or Undead.
    if (!isKeyword && answers.includes(key)) {
      const removes = card.removes.some((kind) => stemsOf(kind) === key);
      levels.set((removes ? "Removes " : "Stops ") + name, cardTouch.acts);
    }
    // Granting a keyword is one engine effect for all of them, so the text says which.
    const givesKeywords = terms.some((term) =>
      term.does.some((mechanic) => /^gives (keywords|movement)$/.test(mechanic)),
    );
    if (printed && !levels.size && isKeyword && givesKeywords)
      levels.set("Gives " + name, cardTouch.acts);
    if (printed && !levels.size) {
      const isHostile = isOwned(key) && indexed.sentences.some((text) => isAgainst(text, key));
      levels.set((isHostile ? "Works against " : "Mentions ") + name, cardTouch.mentions);
    }
    if (has.has(key)) levels.set(has.get(key)!, cardTouch.has);

    const ways = [...levels]
      .map(([label, level]) => ({ label, level }))
      .sort((a, b) => b.level - a.level);
    return { ways, hasSideEffect };
  }

  /** Reads one way of touching an idea, such as "breaks ward" or "side effect on ward". */
  function findWay(value: string): { idea: Idea; cards: Map<string, RelatedCard> } | null {
    const words = value.split(" ");
    for (let skip = 1; skip < words.length; skip++) {
      const idea = findIdea(words.slice(skip).join(" "));
      if (!idea) continue;
      const cards = new Map(
        [...idea.cards, ...idea.sideEffects].filter(([name]) =>
          idea.waysByCard.get(name)!.some((way) => fold(way.label) === value),
        ),
      );
      if (cards.size) return { idea, cards };
    }
    return null;
  }

  function find(value: string): RelatedCards {
    const known = cache.get(value);
    if (known) return known;

    const asked = findWay(value);
    const idea = asked?.idea ?? findIdea(value);
    if (!idea) {
      // The start of a known idea is enough while typing.
      const meant = [...getIndex().names.values()].filter(
        (name) => fold(name).startsWith(value) && findIdea(name),
      );
      if (meant.length === 1) return find(fold(meant[0]));
    }
    const found: RelatedCards = {
      cards: asked?.cards ?? idea?.cards ?? new Map(),
    };
    if (idea) {
      const way = asked ? value : undefined;
      found.about = { name: idea.name, way, waysByCard: idea.waysByCard };
    }
    cache.set(value, found);
    return found;
  }

  /** Ideas worth suggesting, with the cards each finds. An idea has to be printed on at least two cards. */
  let suggestions: { name: string; cards: Set<string> }[] | undefined;
  function listSuggestions() {
    const { cards, names, keywords } = getIndex();
    return [...names].flatMap(([key, name]) => {
      const printed = cards.filter((card) => card.has.has(key) || isPrinted(card, key));
      if (printed.length < 2) return [];
      const acting = cards.filter(
        (card) =>
          hasWords(card.mechanics, key) ||
          card.topics.has(key) ||
          (!keywords.has(key) && card.answers.includes(key)),
      );
      return [{ name, cards: new Set([...printed, ...acting].map(({ card }) => card.name)) }];
    });
  }

  function countIn(among: Row[] = rows): [string, number][] {
    suggestions ??= listSuggestions();
    return suggestions
      .map(({ name, cards }): [string, number] => [
        name,
        among.filter((row) => cards.has(row.card.name)).length,
      ])
      .filter(([, count]) => count)
      .sort((a, b) => b[1] - a[1]);
  }

  /** The ideas that one card touches, and how. */
  const ideasOf = memoise((name: string): IdeaOfCard[] => {
    suggestions ??= listSuggestions();
    const indexed = getIndex().cards.find(({ card }) => card.name === name)!;
    return suggestions
      .filter(({ cards }) => cards.has(name))
      .map((idea) => ({
        name: idea.name,
        ways: waysOf(indexed, stemsOf(idea.name), idea.name).ways,
      }));
  });

  return { find, countIn, ideasOf };
}

/** Such as `Genesis →`, which can need elements: `(F)(F) — Genesis →`. */
const abilityHeading =
  /^(?:(?:\([AEFW]\))+\s*[—–-]\s*)?((?:Genesis|Deathrite)(?: & (?:Genesis|Deathrite))*)\s*(?:→|->)/gm;

/** Transfers name two places. Every other term is about its first argument. */
const subjectsOf = ({ op, arg }: Term) => arg.slice(0, op === "Transfer" ? 2 : 1);

const wordsIn = (text: string) =>
  fold(text)
    .replaceAll("'", "")
    .match(/[\p{L}\p{N}]+/gu) ?? [];

/** Word endings are ignored, so ward also finds Wards and Warded. */
function stem(word: string): string {
  const singular = word.replace(/ies$/, "y");
  const cut = singular.replace(/(ed|ing|es|s|e)$/, "");
  return (cut.length > 2 ? cut : singular).replace(/([bdgklmnprt])\1$/, "$1");
}

const stemsIn = (text: string) => wordsIn(text).map(stem).join(" ");
const anyOf = (phrases: string[]) => `\\b(${phrases.map(stemsIn).join("|")})\\b`;
const friendly = anyOf(["allied", "ally", "your"]);
const harmful = anyOf([
  "destroy",
  "kill",
  "banish",
  "burrow",
  "lose",
  "return each",
  "no damage from",
]);
const keepsOut = anyOf(["can't enter", "can't traverse"]);

/** Whether a sentence names an idea to harm it or keep it out, such as "Destroy all Undead". */
function isAgainst(sentence: string, words: string): boolean {
  if (new RegExp(`${friendly}( \\S+)? ${words}\\b`).test(sentence)) return false;
  const patterns = [
    // The idea is what the verb acts on if it follows within a few words.
    `${harmful}( (?!without)\\S+){0,5}? ${words}\\b`,
    `\\bnon ${words}\\b`,
    `\\b${words}\\b.*${keepsOut}`,
  ];
  return new RegExp(patterns.join("|")).test(sentence);
}

const hasWords = (text: string, words: string) => ` ${text} `.includes(` ${words} `);

function memoise<Result>(compute: (text: string) => Result) {
  const known = new Map<string, Result>();
  return (text: string) => {
    if (!known.has(text)) known.set(text, compute(text));
    return known.get(text)!;
  };
}
