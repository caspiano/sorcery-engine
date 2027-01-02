import { cardTouch, type IdeaOfCard } from "./ideas";

/*
 * Finds cards that work together. One card uses an idea, such as Ward, and another brings it. Both
 * sides come from the printed rules and the engine's analysis, so no pair is written by hand.
 */

export interface Synergy {
  idea: string;
  /** Cards that depend on the idea or name it. */
  uses: string[];
  /** Cards that have it or give it. */
  brings: string[];
}

/** An idea that links a card to a deck. */
export interface SharedIdea {
  idea: string;
  /** Cards in the deck that bring the idea, if the card uses it. */
  from: string[];
  /** Cards in the deck that use the idea, if the card brings it. */
  to: string[];
}

interface Role {
  uses: boolean;
  brings: boolean;
}

/** An idea that this many cards use, or make, says nothing about a pair of them. */
const TOO_MANY_USERS = 30;
const TOO_MANY_MAKERS = 70;

/** Effects that work against an idea instead of bringing it. */
const worksAgainst =
  /^(banishes|breaks|destroys|drops|ends|gives up|ignores|kills|limits|loses|lowers|prevents|removes|silences|stops|takes|works against)\b/i;
/** Taking cards out of a place needs them to be there first. */
const takesFrom = / from (a|the) /i;

export function createSynergies(names: string[], ideasOf: (name: string) => IdeaOfCard[]) {
  const rolesByCard = new Map<string, Map<string, Role>>();
  let common: Map<string, { users: number; makers: number; owners: number }> | undefined;

  function rolesOf(name: string): Map<string, Role> {
    if (!rolesByCard.has(name)) {
      rolesByCard.set(name, new Map(ideasOf(name).map((idea) => [idea.name, roleIn(idea)])));
    }
    return rolesByCard.get(name)!;
  }

  function countCards() {
    const counts = new Map<string, { users: number; makers: number; owners: number }>();
    for (const name of names) {
      for (const idea of ideasOf(name)) {
        if (!counts.has(idea.name)) counts.set(idea.name, { users: 0, makers: 0, owners: 0 });
        const count = counts.get(idea.name)!;
        const has = idea.ways.some((way) => way.level === cardTouch.has);
        const { uses, brings } = roleIn(idea);
        if (uses) count.users++;
        if (has) count.owners++;
        else if (brings) count.makers++;
      }
    }
    return counts;
  }

  /** How much it means that two cards share an idea. Rare ones mean more. */
  function weightOf(idea: string): number {
    common ??= countCards();
    const { users, makers } = common.get(idea)!;
    return users > TOO_MANY_USERS || makers > TOO_MANY_MAKERS ? 0 : 1 / (5 + users);
  }

  function gather(deck: string[]): Synergy[] {
    const ideas = new Map<string, Synergy>();
    for (const name of deck) {
      for (const [idea, { uses, brings }] of rolesOf(name)) {
        if (!weightOf(idea)) continue;
        if (!ideas.has(idea)) ideas.set(idea, { idea, uses: [], brings: [] });
        if (uses) ideas.get(idea)!.uses.push(name);
        if (brings) ideas.get(idea)!.brings.push(name);
      }
    }
    return [...ideas.values()];
  }

  return {
    /** Ideas that some cards of a deck use and others bring, the most telling first. */
    within(deck: string[]): Synergy[] {
      const strength = ({ idea, uses, brings }: Synergy) =>
        weightOf(idea) * Math.sqrt(uses.length * brings.length);
      return gather(deck)
        .filter(({ uses, brings }) => uses.length && brings.some((name) => !uses.includes(name)))
        .sort((a, b) => strength(b) - strength(a));
    },

    /** Ideas that a deck uses while none of its cards bring them, though other cards could. */
    missing(deck: string[]): Synergy[] {
      return gather(deck)
        .filter(({ idea, uses, brings }) => {
          return uses.length && !brings.length && common!.get(idea)!.owners;
        })
        .sort((a, b) => b.uses.length - a.uses.length || weightOf(b.idea) - weightOf(a.idea));
    },

    /** What a card shares with a deck: each idea, and the cards on the other side of it. */
    fit(name: string, deck: Synergy[]): { score: number; shared: SharedIdea[] } {
      const roles = rolesOf(name);
      let score = 0;
      const shared: (SharedIdea & { strength: number })[] = [];
      for (const { idea, uses, brings } of deck) {
        const role = roles.get(idea);
        if (!role) continue;
        const others = (cards: string[]) => cards.filter((card) => card !== name);
        const from = role.uses ? others(brings) : [];
        const to = role.brings ? others(uses) : [];
        const partners = new Set([...from, ...to]);
        if (!partners.size) continue;
        const strength = weightOf(idea) * Math.sqrt(partners.size);
        score += strength;
        shared.push({ idea, from, to, strength });
      }
      shared.sort((a, b) => b.strength - a.strength);
      return { score, shared };
    },
    gather,
  };
}

function roleIn({ ways }: IdeaOfCard): Role {
  const role = { uses: false, brings: false };
  for (const { label, level } of ways) {
    const isEffect = level === cardTouch.acts;
    if (
      level === cardTouch.has ||
      (isEffect && !worksAgainst.test(label) && !takesFrom.test(label))
    ) {
      role.brings = true;
    }
    const isNamed =
      (level === cardTouch.depends || level === cardTouch.mentions) && !worksAgainst.test(label);
    if (isNamed || (isEffect && takesFrom.test(label))) role.uses = true;
  }
  return role;
}
