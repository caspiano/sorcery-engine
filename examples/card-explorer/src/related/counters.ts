import { capitalise } from "../data/names";
import type { Ability, Action, Duels, Row, Term } from "../data/types";
import type { RelatedCard, RelatedCards } from "./types";

/*
 * Which cards answer a card, and how. Two parts of the engine decide this, and no card is named here.
 *
 * Test games of every card against every other one come from the optional data. The card compiler
 * lists what each ability does. That says which limit is at work, and adds cards that the same limit
 * must stop as well but that the test games did not show.
 */

type WayKey = "stop" | "remove" | "hold" | "block";

/** Every way to answer a card, and the word that asks for it, as in `counters:"stops Cherubim"`. */
const ways: Record<WayKey, { label: string; word: string }> = {
  stop: { label: "Stops what it does", word: "stops" },
  remove: { label: "Removes it", word: "removes" },
  hold: { label: "Slows it down", word: "slows" },
  block: { label: "Blocks it from hand", word: "blocks" },
};
const wayOrder = Object.keys(ways) as WayKey[];

interface Answer extends RelatedCard {
  way: WayKey;
  /** 3 works by itself, 2 needs a set-up, 1 only helps. */
  level: number;
  /** The limit that makes it work, such as "limits draws". */
  limit?: string;
  /** It follows from the rules, but no test game showed it. */
  untested?: boolean;
}

interface CounterData {
  /** Card names in the order that the packed numbers mean. */
  names: string[];
  rows: Row[];
  duels: Duels;
  /** Avatar to [rival, wins, games, expected win rate]. */
  matchups: Record<string, [string, number, number, number][]>;
  /** Cards that a card is played with, and how often. */
  partners: (name: string) => [string, number][];
  popularity: (name: string) => number;
}

export function createCounters({
  names,
  rows,
  duels,
  matchups,
  partners,
  popularity,
}: CounterData) {
  const typeOf = new Map(rows.map(({ card }) => [card.name, card.type]));
  const isAvatar = (name: string) => typeOf.get(name) === "Avatar";
  const cache = new Map<string, RelatedCards>();
  const absent = new Set(duels.absent);

  /** Threat to answering card to the ways it works. Slow to build, so it waits for the first question. */
  let answerTable: Map<string, Map<string, Answer[]>> | undefined;
  const answersTo = (threat: string) => (answerTable ??= buildTable()).get(threat)!;

  function buildTable() {
    const table = new Map(rows.map(({ card }) => [card.name, new Map<string, Answer[]>()]));
    readTestGames(table);
    const effects = rows.map((row) => ({ name: row.card.name, ...effectsOf(row) }));
    noteHealing(table, effects);
    addLimits(table, effects);

    // What stops exactly this card comes first, then how good each answer is. Popular cards win ties.
    for (const answers of table.values()) {
      for (const [name, found] of answers) {
        for (const answer of found) answer.score = strengthOf(answer) * 1e5 + popularity(name);
        found.sort(
          (a, b) => b.score - a.score || wayOrder.indexOf(a.way) - wayOrder.indexOf(b.way),
        );
      }
    }
    return table;
  }

  function readTestGames(table: Map<string, Map<string, Answer[]>>) {
    for (const [name, lists] of Object.entries(duels.answers)) {
      for (const [line, packed] of lists) {
        const [way, level, reason] = duels.lines[line];
        for (const id of unpackNumbers(packed)) {
          addAnswer(table, names[id], name, {
            way: way as WayKey,
            level,
            reason,
            score: 0,
          });
        }
      }
    }
  }

  /** Life that comes back was still lost, so a card that heals does not keep the threat from hurting you. */
  function noteHealing(table: Map<string, Map<string, Answer[]>>, effects: CardEffects[]) {
    const healers = effects.filter((card) => card.heals);
    for (const answers of table.values()) {
      for (const { name } of healers) {
        for (const answer of answers.get(name) ?? []) {
          if (answer.way !== "stop") continue;
          answer.reason = answer.reason
            .replace("It can't hurt you.", "Heals what you lose.")
            .replace("Less of this: hurt you.", "Heals some of what you lose.");
        }
      }
    }
  }

  /** Names the limit behind an answer, and extends it to other cards that do the limited thing. */
  function addLimits(table: Map<string, Map<string, Answer[]>>, effects: CardEffects[]) {
    for (const { name, limits } of effects) {
      const stops = (threat: string) =>
        (table.get(threat)!.get(name) ?? []).filter((answer) => answer.way === "stop");

      for (const { on, label, wholeGame } of limits) {
        for (const threats of cardsByAction(on, name, effects).values()) {
          const confirmed = threats.filter((threat) => stops(threat).length);
          for (const answer of confirmed.flatMap(stops)) {
            if (answer.limit) continue;
            answer.limit = label;
            answer.reason = `${capitalise(label)}. ${answer.reason}`;
          }
          // Where a limit on the whole game worked for most of them, it holds for the rest too. Where
          // it did not, doing the thing once may still be allowed.
          const holdsForAll =
            wholeGame && confirmed.length > 1 && 2 * confirmed.length >= threats.length;
          if (!holdsForAll) continue;
          for (const threat of threats.filter((threat) => !stops(threat).length)) {
            addAnswer(table, threat, name, {
              way: "stop",
              level: 1,
              limit: label,
              untested: true,
              reason: `${capitalise(label)}. By the rules.`,
              score: 0,
            });
          }
        }
      }
    }
  }

  /** The cards that do the limited thing, grouped by exactly what they do. */
  function cardsByAction(limited: string | undefined, limiter: string, effects: CardEffects[]) {
    const groups = new Map<string, string[]>();
    for (const { name, actions } of effects) {
      if (name === limiter || isAvatar(name)) continue;
      for (const [action, subjects] of actions) {
        if (!subjects.has(limited)) continue;
        if (!groups.has(action)) groups.set(action, []);
        groups.get(action)!.push(name);
      }
    }
    return groups;
  }

  function againstCard(name: string, way?: string): RelatedCards {
    const key = `${way} ${name}`;
    if (!cache.has(key)) {
      const answers = answersTo(name);
      const cards = new Map<string, RelatedCard>();
      for (const [answer, found] of answers) {
        const best = found.find((one) => !way || one.way === way);
        if (best) cards.set(answer, best);
      }
      const waysByCard = new Map(
        [...answers].map(([answer, found]) => [
          answer,
          found.map(({ way }) => ({
            label: ways[way].label,
            level: wayOrder.length - wayOrder.indexOf(way),
          })),
        ]),
      );
      const asked = way && ways[way as WayKey].label.toLowerCase();
      cache.set(key, { cards, about: { name, way: asked, waysByCard } });
    }
    return cache.get(key)!;
  }

  /** Credits each card for the threats it answers, weighted by how often they are played. */
  function againstPool(threats: [string, number][], exclude: string[] = []) {
    const worthOfLevel: Record<number, number> = { 3: 1, 2: 0.5, 1: 0.15 };
    const pool = threats.filter(([name]) => typeOf.has(name) && !isAvatar(name));
    const found = new Map<string, { score: number; answered: { worth: number; name: string }[] }>();
    for (const [threat, weight] of pool) {
      for (const [name, answer] of againstCard(threat).cards) {
        if (exclude.includes(name)) continue;
        if (!found.has(name)) found.set(name, { score: 0, answered: [] });
        const entry = found.get(name)!;
        const { level } = answer as Answer;
        const worth = weight * worthOfLevel[level];
        entry.score += worth;
        if (level > 1) entry.answered.push({ worth, name: threat });
      }
    }

    const cards = new Map<string, RelatedCard>();
    for (const [name, { score, answered }] of found) {
      if (!answered.length) continue;
      const names = answered.sort((a, b) => b.worth - a.worth).map((threat) => threat.name);
      const more = names.length > 3 ? ` and ${names.length - 3} more` : "";
      cards.set(name, {
        score: score + popularity(name) / 1e6,
        reason: `Answers ${names.length} of ${threats.length}: ${names.slice(0, 3).join(", ")}${more}`,
      });
    }
    return cards;
  }

  /** An avatar is answered by what beats its usual spells, and by avatars with a better record. */
  function againstAvatar(avatar: string): RelatedCards {
    const spells = partners(avatar).filter(
      ([name]) => !["Avatar", "Site"].includes(typeOf.get(name)!),
    );
    const cards = againstPool(spells, [avatar]);
    // Only avatars whose record is clearly better than overall strength predicts.
    for (const [rival, wins, games, expected] of matchups[avatar] ?? []) {
      cards.set(rival, {
        score: 1e6 + wins / games - expected / 100,
        reason:
          `Won ${Math.round((100 * wins) / games)}% of ${games} recorded games ` +
          `against ${avatar}, ${expected}% expected`,
      });
    }
    return { cards };
  }

  return {
    ways,

    against: (name: string, way?: string) =>
      isAvatar(name) ? againstAvatar(name) : againstCard(name, way),

    againstAll: (names: string[]) => {
      const threats = names.filter((name) => typeOf.has(name) && !isAvatar(name));
      return againstPool(threats.map((name) => [name, 1]));
    },

    /** Splits "stops Cherubim" into a way and a card. No card name starts with one of those words. */
    readQuestion(value: string): { name: string; way?: WayKey } {
      const [word] = value.split(" ");
      const way = wayOrder.find((key) => ways[key].word === word);
      const name = value.slice(word.length + 1);
      return way && name ? { name, way } : { name: value };
    },

    limitOnAnswers: (name: string) =>
      absent.has(name)
        ? "It is gone again before your turn, so nothing can remove it then. What works is keeping it from being cast, or an effect that is already there when it arrives."
        : "",
  };
}

function addAnswer(
  table: Map<string, Map<string, Answer[]>>,
  threat: string,
  name: string,
  answer: Answer,
) {
  const answers = table.get(threat)!;
  if (!answers.has(name)) answers.set(name, []);
  answers.get(name)!.push(answer);
}

function strengthOf({ way, level, limit, untested }: Answer): number {
  if (untested) return 1.5;
  return way === "stop" && (level === 3 || limit) ? 4 : level;
}

/** A list of card numbers, with one character for each gap between them. The first character skips ahead. */
function unpackNumbers(packed: string): number[] {
  const digits = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
  const numbers: number[] = [];
  let number = -1;
  for (const character of packed) {
    const gap = digits.indexOf(character);
    number += gap || digits.length - 1;
    if (gap) numbers.push(number);
  }
  return numbers;
}

interface CardEffects {
  name: string;
  /** What it blocks or replaces for as long as the effect lasts. */
  limits: { on?: string; label: string; wholeGame: boolean }[];
  /** Everything else it does, with what each action is about. */
  actions: Map<string, Set<string | undefined>>;
  heals: boolean;
}

const lastingDurations = ["Continuous", "SourcePresent", "NextTurn", "Turn"];
const rolesForEveryone = ["Opponent", "Enemy", "Each", "Any"];
const rolesForSome = ["Location", "Selected", "Host", "Ally"];
/** Scopes where a player can't get away from the limit by acting somewhere else. */
const wholeRealm = ["Unspecified", "Realm", "Top"];

function effectsOf({ abilities }: Row): Omit<CardEffects, "name"> {
  const limits: CardEffects["limits"] = [];
  const actions: CardEffects["actions"] = new Map();
  for (const ability of abilities.filter((ability) => ability.hook !== "Keyword")) {
    for (const action of ability.does) {
      const term = ability.terms[action.step];
      if (!isRestriction(action, term)) {
        actions.set(
          [action.verb, action.resource, action.role].join(" "),
          subjectsOf(action, term),
        );
        continue;
      }
      const label =
        term.does.find((name) => name.startsWith("limits")) ??
        term.does.find((name) => name !== "restricts itself");
      const forEveryone = rolesForEveryone.includes(action.role);
      const affectsOthers = forEveryone || rolesForSome.includes(action.role);
      if (!label || !affectsOthers || !lastingDurations.includes(term.duration)) continue;
      const wholeGame = forEveryone && wholeRealm.includes(term.scope);
      limits.push({ on: action.resource, label, wholeGame });
    }
  }
  return { limits, actions, heals: abilities.some(healsYou) };
}

const isRestriction = (action: Action, term: Term) =>
  ["Stop", "Change"].includes(action.verb) &&
  term.op === "Write" &&
  ["Prevent", "Replace"].includes(term.arg[1]);

/** What an action is about: its verb, what the verb changes, and what the engine writes, reads or moves. */
const subjectsOf = (action: Action, term: Term) =>
  new Set([
    action.verb,
    action.resource,
    ["Write", "Read", "Transfer"].includes(term.op) ? term.arg[0] : undefined,
  ]);

const healsYou = (ability: Ability) =>
  ability.does.some(
    ({ verb, role }) => verb === "Heal" && ["Controller", "Each", "Any"].includes(role),
  );
