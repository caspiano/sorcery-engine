import type { Row } from "../data/types";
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

/** What a deck offers to other cards. */
export interface DeckIdeas {
  ideas: Synergy[];
  /** How much of each element all its sites provide together. Undefined without sites. */
  provided?: Record<string, number>;
}

interface Role {
  uses: boolean;
  brings: boolean;
}

/** An idea that this many cards use, or make, says nothing about a pair of them. */
const TOO_MANY_USERS = 30;
const TOO_MANY_MAKERS = 70;
/** Many cards care about the ground, but a site is there to be used by all of them. */
const WEIGHT_OF_GROUND = 0.05;
const WATER = "water sites";
const LAND = "land sites";
/** How much is left of the score of a spell whose elements the sites don't provide at all. */
const SHARE_IF_UNCASTABLE = 0.1;
const WEIGHT_OF_ELEMENT = 0.03;

/** Effects that work against an idea instead of bringing it. */
const worksAgainst =
  /^(banishes|breaks|destroys|drops|ends|gives up|ignores|kills|limits|loses|lowers|prevents|removes|silences|stops|takes|works against)\b/i;
/** Taking cards out of a place needs them to be there first. */
const takesFrom = / from (a|the) /i;

export function createSynergies(rows: Row[], ideasOf: (name: string) => IdeaOfCard[]) {
  const rowsByName = new Map(rows.map((row) => [row.card.name, row]));
  const rolesByCard = new Map<string, Map<string, Role>>();
  let common: Map<string, { users: number; makers: number; owners: number }> | undefined;

  function rolesOf(name: string): Map<string, Role> {
    if (!rolesByCard.has(name)) {
      const roles = new Map(ideasOf(name).map((idea) => [idea.name, roleIn(idea)]));
      for (const [ground, role] of groundRoles(rowsByName.get(name)!)) roles.set(ground, role);
      rolesByCard.set(name, roles);
    }
    return rolesByCard.get(name)!;
  }

  function countCards() {
    const counts = new Map<string, { users: number; makers: number; owners: number }>();
    for (const name of rowsByName.keys()) {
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
    if (idea === WATER || idea === LAND) return WEIGHT_OF_GROUND;
    common ??= countCards();
    const { users, makers } = common.get(idea)!;
    return users > TOO_MANY_USERS || makers > TOO_MANY_MAKERS ? 0 : 1 / (5 + users);
  }

  function gather(copies: Map<string, number>): DeckIdeas {
    const sites = [...copies].filter(([name]) => rowsByName.get(name)!.card.type === "Site");
    const ideas = ideasIn([...copies.keys()]);
    if (!sites.length) return { ideas };
    const provided: Record<string, number> = {};
    for (const [name, count] of sites) {
      for (const [element, amount] of Object.entries(rowsByName.get(name)!.card.thresholds)) {
        provided[element] = (provided[element] ?? 0) + amount * count;
      }
    }
    return { ideas, provided };
  }

  function ideasIn(deck: string[]): Synergy[] {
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

  /** Puts cards of the sites' own elements first, and the ones they can't cast last. */
  function castable(name: string, score: number, provided: Record<string, number>): number {
    const { type, thresholds } = rowsByName.get(name)!.card;
    const needed = Object.entries(thresholds).filter(([, amount]) => amount);
    if (!needed.length || type === "Avatar") return score;
    const total = Object.values(provided).reduce((sum, amount) => sum + amount, 0) || 1;
    const share = needed.reduce((sum, [element]) => sum + (provided[element] ?? 0) / total, 0);
    const ownElement = (WEIGHT_OF_ELEMENT * share) / needed.length;
    // A site needs nothing to be played.
    if (type === "Site") return score + ownElement;
    const covered = Math.min(
      ...needed.map(([element, amount]) => Math.min(1, (provided[element] ?? 0) / amount)),
    );
    return (score + ownElement) * (SHARE_IF_UNCASTABLE + (1 - SHARE_IF_UNCASTABLE) * covered);
  }

  return {
    /** Ideas that some cards of a deck use and others bring, the most telling first. */
    within(deck: string[]): Synergy[] {
      const strength = ({ idea, uses, brings }: Synergy) =>
        weightOf(idea) * Math.sqrt(uses.length * brings.length);
      return ideasIn(deck)
        .filter(({ uses, brings }) => uses.length && brings.some((name) => !uses.includes(name)))
        .sort((a, b) => strength(b) - strength(a));
    },

    /** Ideas that a deck uses while none of its cards bring them, though other cards could. */
    missing(deck: string[]): Synergy[] {
      return ideasIn(deck)
        .filter(({ idea, uses, brings }) => {
          return uses.length && !brings.length && (common?.get(idea)?.owners ?? true);
        })
        .sort((a, b) => b.uses.length - a.uses.length || weightOf(b.idea) - weightOf(a.idea));
    },

    /** What a card shares with a deck: each idea, and the cards on the other side of it. */
    fit(name: string, { ideas, provided }: DeckIdeas): { score: number; shared: SharedIdea[] } {
      const roles = rolesOf(name);
      let score = 0;
      const shared: (SharedIdea & { strength: number })[] = [];
      for (const { idea, uses, brings } of ideas) {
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
      return { score: provided ? castable(name, score, provided) : score, shared };
    },
    gather,
  };
}

/** Water and land sites, and the cards that need one or the other under them. */
function groundRoles({ card, abilities }: Row): Map<string, Role> {
  const uses = (isUser: boolean) => ({ uses: isUser, brings: false });
  const brings = { uses: false, brings: true };
  const roles = new Map<string, Role>();
  const terms = abilities.flatMap((ability) => ability.terms);
  const checksWater = (state: string) =>
    terms.some(({ reads, arg }) => reads === "Water" && arg[1] === state);

  // Only these two keywords take a unit below the surface.
  if ("submerge" in card.keywords || checksWater("Present")) roles.set(WATER, uses(true));
  if ("burrowing" in card.keywords || checksWater("Absent")) roles.set(LAND, uses(true));
  const floods = terms.some(
    ({ writes, arg }) => writes === "Water" && ["Set", "Grant"].includes(arg[1]),
  );
  if (floods) roles.set(WATER, { uses: roles.get(WATER)?.uses ?? false, brings: true });
  if (card.type === "Site" && !card.token) {
    const ground = card.thresholds.water ? WATER : LAND;
    roles.set(ground, { ...brings, uses: roles.get(ground)?.uses ?? false });
  }
  return roles;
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
