import { closestNames, fold } from "../data/names";
import type { RelatedData, Row } from "../data/types";
import { createCounters } from "./counters";
import { createIdeas } from "./ideas";
import { createSameJob } from "./same-job";
import { createSynergies } from "./synergies";
import type { RelatedCard, RelatedCards } from "./types";

/** The optional data behind each field. The other fields need only the engine. */
const dataFor: Record<string, keyof RelatedData | undefined> = {
  with: "with",
  similar: "similar",
  counters: "duels",
};

export type RelatedLookup = ReturnType<typeof createRelatedLookup>;

/** Looks up the cards behind `interacts:`, `counters:`, `with:`, `similar:` and `purpose:`. */
export function createRelatedLookup(data: RelatedData, rows: Row[]) {
  const idByName = new Map(data.names.map((name, id) => [fold(name), id]));
  const cache = new Map<string, RelatedCards>();

  /** How many players listed a card. */
  const popularity = (name: string) => data.with?.[data.names.indexOf(name)]?.[0] ?? 0;

  const sameJob = createSameJob(rows);
  const ideas = createIdeas(rows, popularity);
  const counters = createCounters({
    rows,
    duels: data.duels ?? { lines: [], answers: {}, absent: [] },
    matchups: data.matchups?.rows ?? {},
    partners: (name) =>
      [...partnersOf(idByName.get(fold(name))!)]
        .filter(([, card]) => card.score > 0)
        .map(([partner, card]) => [partner, card.rate!]),
    popularity,
  });

  function cardNamed(value: string, field: string): number {
    const ids = closestNames(value, [...idByName.keys()]).map((name) => idByName.get(name)!);
    if (ids.length === 1) return ids[0];
    if (!ids.length) {
      throw Error(`No card has a name like that. Check the name after ${field}:`);
    }
    const some = ids.slice(0, 3).map((id) => data.names[id]);
    throw Error(
      `Several cards match: ${some.join(", ")}${andMore(ids.length - 3)}. Type more of the name after ${field}:`,
    );
  }

  /** `with` rows hold the number of players, then five numbers for each partner. */
  function partnersOf(id: number): Map<string, RelatedCard> {
    const [listed, ...packed] = data.with?.[id] ?? [];
    const partners = new Map<string, RelatedCard>();
    for (let i = 0; i < packed.length; i += 5) {
      const [partner, score, rate, usual, players] = packed.slice(i, i + 5);
      partners.set(data.names[partner], {
        score: score / 1000,
        rate,
        usual,
        players,
        reason:
          `${players.toLocaleString()} of ${listed.toLocaleString()} players · ` +
          `In ${rate}% of lists with ${data.names[id]}, ${usual}% without`,
      });
    }
    return partners;
  }

  function partnersOfDeck(picks: string[]): Map<string, RelatedCard> {
    const scores = new Map<string, { score: number; name: string }[]>();
    for (const name of picks) {
      const id = idByName.get(fold(name));
      if (id === undefined) continue;
      for (const [partner, { score }] of partnersOf(id)) {
        if (score <= 0 || picks.includes(partner)) continue;
        if (!scores.has(partner)) scores.set(partner, []);
        scores.get(partner)!.push({ score, name });
      }
    }
    return new Map(
      [...scores].map(([partner, found]) => {
        const names = found.sort((a, b) => b.score - a.score).map((pick) => pick.name);
        return [
          partner,
          {
            score: found.reduce((total, { score }) => total + score / picks.length, 0),
            reason: `Played with ${names.slice(0, 3).join(", ")}${andMore(names.length - 3)}`,
          },
        ];
      }),
    );
  }

  /** `similar` rows hold three numbers for each card: its id, a score and a reason. */
  function similarTo(id: number): Map<string, RelatedCard> {
    const packed = data.similar?.[id] ?? [];
    const found = new Map<string, RelatedCard>();
    for (let i = 0; i < packed.length; i += 3) {
      const [card, score, reason] = packed.slice(i, i + 3);
      found.set(data.names[card], { score: score / 100, reason: data.reasons![reason] });
    }
    return found;
  }

  function lookUpCard(field: string, id: number, way?: string): RelatedCards {
    const name = data.names[id];
    switch (field) {
      case "with":
        return { cards: partnersOf(id) };
      case "counters":
        return counters.against(name, way);
      case "purpose":
        return { cards: sameJob(name) };
      default:
        return { cards: similarTo(id) };
    }
  }

  return {
    /** Expects a folded value. The picks are needed only for `with:deck` and `counters:deck`. */
    find(field: string, value: string, picks?: string[]): RelatedCards {
      const needed = dataFor[field];
      if (needed && !data[needed]) {
        throw Error(`${field}: needs extra data, which this copy was built without`);
      }
      if (field === "interacts") {
        const found = ideas.find(value);
        if (found.cards.size) return found;
        throw Error(
          idByName.has(value)
            ? "That is a card. Use counters: or with: instead of interacts:"
            : "No card mentions that. Use a keyword, a minion type or a word from the rules with interacts:",
        );
      }
      if (/^(deck|picked)$/.test(value) && (field === "with" || field === "counters")) {
        if (!picks) throw Error(`${field}:deck needs the deck in the browser`);
        return {
          cards: field === "with" ? partnersOfDeck(picks) : counters.againstAll(picks),
        };
      }
      const { name, way } = field === "counters" ? counters.readQuestion(value) : { name: value };
      const id = cardNamed(name, field);
      const key = [field, way, id].join();
      if (!cache.has(key)) cache.set(key, lookUpCard(field, id, way));
      return cache.get(key)!;
    },

    /** The card that a typed name stands for. */
    nameOf(value: string): string | null {
      try {
        return data.names[cardNamed(counters.readQuestion(value).name, "")];
      } catch {
        return null;
      }
    },

    /** Words worth suggesting for `interacts:`, with the number of these rows that each finds. */
    ideasIn: ideas.countIn,
    /** Which cards of a deck work together. */
    synergies: createSynergies(data.names, ideas.ideasOf),
    /** Why a short list of answers can be the whole list. */
    limitOnAnswers: counters.limitOnAnswers,
    counterWays: counters.ways,
  };
}

const andMore = (n: number) => (n > 0 ? ` and ${n} more` : "");
