import { capitalise, spaced } from "./data/names";
import type { Ability, Quantity, Term } from "./data/types";

/* Plain wording for engine terms. The raw terms stay available under each ability. */

const lower = (name: string) => spaced(name).toLowerCase();

const who: Record<string, string> = {
  Controller: "you",
  Source: "this card",
  Each: "each one affected",
  Selected: "a chosen card",
  Ally: "an ally",
  Location: "the location",
  Enemy: "an enemy",
  Bearer: "the bearer",
  Owner: "the owner",
  Secondary: "another card",
  Opponent: "the opponent",
  Any: "anyone",
  Host: "the host",
};

const where: Record<string, string> = {
  Here: "here",
  Nearby: "nearby",
  Adjacent: "adjacent",
  AtDestination: "at the destination",
  AlongPath: "along a path",
  Realm: "anywhere in the realm",
  Top: "top of the deck",
  Forward: "in front",
  OuterRows: "the outer rows",
  Horizontal: "sideways",
  Region: "same body of water or land",
  ConnectedRivers: "connected Rivers",
};

const branches: Record<string, string> = {
  Optional: "optional",
  Alternative: "one of several",
  PerItem: "for each",
  Success: "if it succeeds",
  OnArrival: "on arrival",
  Delayed: "later",
};

const durations: Record<string, string> = {
  Turn: "this turn",
  NextTurn: "until next turn",
  Permanent: "permanently",
  NextUntap: "until the next untap",
  SourcePresent: "while this is in the realm",
  UntilReplaced: "until replaced",
};

const hooks: Record<string, string> = {
  Static: "Always on",
  Cast: "When cast",
  StartOfTurn: "Start of turn",
  EndOfTurn: "End of turn",
  AttackResponse: "When attacked",
  "-": "Characteristics",
};

const nouns: Record<string, string> = {
  CastThreshold: "casting threshold",
  CastCost: "casting cost",
  SelfMovement: "own movement",
  DeathsDoor: "Death's Door",
  Existence: "whether it is in the realm",
  Region: "region (surface, underground, underwater or void)",
  Location: "position",
  PrivateSpell: "a set-aside spell",
  DeckOrder: "deck order",
  SettledDamage: "damage already dealt",
  Defence: "defending",
  Ward: "Ward",
  Stealth: "Stealth",
  Targetable: "whether it can be targeted",
  Activation: "whether it was already used",
  SkipUntap: "whether it skips untapping",
};

const effectLabels: Record<string, string> = {
  "Write.Damage.Add": "Deals damage",
  "Write.Existence.Remove": "Leaves the realm",
  "Write.Existence.Create": "Enters the realm",
  "Write.Existence.Prevent": "Stops it entering the realm",
  "Write.Tapped.Set": "Taps",
  "Write.Tapped.Clear": "Untaps",
  "Write.Tapped.Prevent": "Can't be tapped",
  "Write.SkipUntap.Set": "Skips untapping",
  "Write.Location.Replace": "Moves",
  "Write.Location.Set": "Places",
  "Write.Region.Replace": "Changes region",
  "Write.Region.Set": "Sets region",
  "Write.Region.Grant": "Can use another region",
  "Write.Disabled.Set": "Disables",
  "Write.Disabled.Clear": "Ends disabled",
  "Write.Ward.Set": "Gives Ward",
  "Write.Ward.Clear": "Breaks Ward",
  "Write.Stealth.Set": "Gives Stealth",
  "Write.Stealth.Clear": "Breaks Stealth",
  "Write.Water.Set": "Floods",
  "Write.Water.Grant": "Floods",
  "Write.Water.Remove": "Stops being a water site",
  "Write.Water.Clear": "Stops being a water site",
  "Write.Power.Add": "Changes power",
  "Write.Life.Add": "Changes life",
  "Write.Life.Remove": "Loses life",
  "Write.Life.Spend": "Pays life",
  "Write.Mana.Add": "Provides mana",
  "Write.Mana.Spend": "Spends mana",
  "Write.CastCost.Add": "Changes casting cost",
  "Write.DeckOrder.Reorder": "Reorders or shuffles a deck",
  "Write.Activation.Set": "Marks this as used",
  "Write.Attack.Prevent": "Can't attack",
  "Write.Defence.Prevent": "Can't defend",
  "Write.Intercept.Prevent": "Can't intercept",
  "Write.Movement.Prevent": "Can't move",
  "Write.SelfMovement.Prevent": "Can't move itself",
  "Write.Targetable.Prevent": "Can't be targeted",
  "Write.Victory.Set": "Can decide the game",
  ForceStep: "Forces a step",
  ResolveCopiedMagic: "Resolves a copied Magic",
  "Transfer.Spellbook.Hand": "Takes a spell into hand",
  "Transfer.Atlas.Hand": "Takes a site into hand",
  "Transfer.Realm.Hand": "Returns to hand",
  "Transfer.Realm.Cemetery": "Goes to the cemetery",
  "Transfer.Realm.Banished": "Banishes from the realm",
};

const writeVerbs: Record<string, string> = {
  Grant: "Gives",
  Add: "Changes",
  Set: "Sets",
  Remove: "Removes",
  Clear: "Clears",
  Replace: "Changes",
  Prevent: "Prevents",
  Create: "Creates",
  Spend: "Spends",
  Reorder: "Reorders",
  Multiply: "Multiplies",
};

const piles: Record<string, string> = {
  Realm: "the realm",
  Banished: "the banished pile",
  PrivateSpell: "a set-aside pile",
  Escrow: "a set-aside pile",
};

const pileName = (name: string) => piles[name] ?? "the " + lower(name);

export const nounFor = (name: string) => nouns[name] ?? lower(name);

export const hookName = (hook: string) => hooks[hook] ?? spaced(hook);

export function termLabel({ op, arg, effect }: Pick<Term, "op" | "arg" | "effect">): string {
  if (effectLabels[effect]) return effectLabels[effect];
  const [first, second] = arg;
  switch (op) {
    case "Write":
      return `${writeVerbs[second] ?? spaced(second)} ${nounFor(first)}`;
    case "Transfer":
      return `Moves from ${pileName(first)} to ${pileName(second)}`;
    case "Read":
      return nounFor(first);
    case "Listen":
    case "Emit":
      return first === "Entry" ? "entering a site" : lower(first);
    default:
      return spaced(op);
  }
}

/** Words on a button, and the query it adds. */
export interface SearchLink {
  text: string;
  query: string;
}

export interface AbilityStep {
  links: SearchLink[];
  who: string;
  where: string;
  symmetry: string;
  /** Whether it is optional, and how long it lasts. */
  timing: string;
  /** Amounts and conditions. */
  details: string[];
}

export interface AbilityDescription {
  when: string;
  tags: string[];
  steps: AbilityStep[];
  checks: SearchLink[];
  triggers: SearchLink[];
  events: SearchLink[];
}

/** What the engine says the ability does, by the names the search uses. */
export function describeAbility(ability: Ability): AbilityDescription {
  const tags = new Set<string>();
  const steps = new Map<string, AbilityStep>();
  const checks = new Map<string, SearchLink>();
  const triggers = new Map<string, SearchLink>();
  const events = new Map<string, SearchLink>();
  const aside: Record<string, Map<string, SearchLink> | undefined> = {
    Read: checks,
    Listen: triggers,
    Emit: events,
  };

  for (const [index, term] of ability.terms.entries()) {
    const action = ability.does.find(({ step }) => step === index);
    if (!action && !term.does.length) {
      if (term.payment) continue;
      const tag = tagFor(term);
      const list = aside[term.op];
      if (tag) tags.add(tag);
      else if (list) {
        // The heading already names start, end and cast triggers.
        const inHeading = term.op === "Listen" && ability.hook.startsWith(term.arg[0]);
        const text = termLabel(term);
        if (!inHeading && term.arg[0] !== "Random")
          list.set(text, { text, query: effectQuery(term) });
      }
      // Upkeep, such as marking a card as used, matters only when nothing else says what it does.
      if (tag || list || ability.does.length) continue;
    }

    const links = term.does.length
      ? term.does.map((mechanic) => ({
          text: mechanic === "restricts itself" ? termLabel(term) : capitalise(mechanic),
          query: "does:" + JSON.stringify(mechanic),
        }))
      : [{ text: termLabel(term), query: effectQuery(term) }];
    const step: AbilityStep = {
      links,
      who:
        term.role === "Selected" && action?.targeted
          ? "the target"
          : (who[term.role] ?? lower(term.role)),
      where: where[term.scope] ?? "",
      symmetry: term.symmetry[0] ?? "",
      timing: [branches[term.branch], durations[term.duration]].filter(Boolean).join(", "),
      details: [],
    };
    // Steps that read the same are shown once, with the details of each.
    const key = JSON.stringify([links, step.who, step.where, step.timing]);
    if (!steps.has(key)) steps.set(key, step);
    const { details } = steps.get(key)!;
    const detail = [
      amountText(action ? action.quantity : term.quantity),
      ...term.condition.map((condition) => conditionText(condition, links)),
    ]
      .filter(Boolean)
      .join(" · ");
    if (detail && !details.includes(detail)) details.push(detail);
  }

  return {
    when: hookName(ability.hook),
    tags: [...tags],
    steps: [...steps.values()],
    checks: [...checks.values()],
    triggers: [...triggers.values()],
    events: [...events.values()],
  };
}

const effectQuery = (term: Term) => "effect=" + JSON.stringify(term.effect);

function tagFor(term: Term): string | undefined {
  if (term.op === "Choice") return "involves a choice";
  if (term.op === "Hidden") return "uses hidden information";
  if (term.op === "Rng" || term.effect === "Emit.Random") return "random";
}

function amountText(quantity?: Quantity): string {
  if (!quantity) return "";
  const { min, max } = quantity;
  if (max == null) return `${min} or more`;
  if (min !== max) return `${min} to ${max}`;
  return min === 1 ? "" : `amount ${min}`;
}

/** Some conditions are program code, or only repeat the effect's name. Those stay with the raw terms. */
function conditionText(condition: string, links: SearchLink[]): string {
  const isCode =
    /[=({/_]|[a-z][A-Z]|\b(packets?|occurrences?|physical|recorded|request)\b|^(Always|source active)$/;
  const repeatsName = links.some(({ text }) =>
    text.toLowerCase().includes(condition.toLowerCase()),
  );
  if (isCode.test(condition) || repeatsName) return "";
  return condition === "entry" ? "when it enters" : condition;
}
