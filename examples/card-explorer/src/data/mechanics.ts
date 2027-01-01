import { fold } from "./names";
import type { Action, Card, Term } from "./types";

/**
 * Plain words for what the engine says an ability does: a verb, for some verbs what it acts on, and
 * who it applies to. `Control Source` is more specific than `Control`, so it wins.
 */
const actionsByMechanic: Record<string, string[]> = {
  // Removal
  "deals damage": ["Damage"],
  kills: ["Kill"],
  destroys: ["Destroy"],
  "destroys sites": ["Destroy Site"],
  sacrifices: ["Sacrifice"],
  banishes: ["Banish", "Banish Realm"],
  "banishes from a cemetery": ["Banish Cemetery"],
  "banishes from a hand": ["Banish Hand"],
  "banishes from a spellbook": ["Banish Spellbook"],
  "returns to hand": ["Return Realm"],
  "returns from a cemetery": ["Return Cemetery"],

  // Hands and decks
  "draws cards": ["Draw"],
  "discards cards": ["Discard Hand"],
  "discards from a spellbook": ["Discard Spellbook"],
  "searches a deck": ["Search"],
  "reorders a deck": ["Change DeckOrder"],
  "reveals cards": ["Reveal"],
  "looks at cards": ["Look"],

  // New cards in the realm
  summons: ["Summon"],
  conjures: ["Conjure"],
  "plays sites": ["Play"],
  "casts spells": ["Cast", "Give Spellcasting"],
  "opens more places to play": ["Give Site", "Give Location"],
  "uses the collection": ["Take Collection", "Banish Collection", "Return Collection"],

  // Fighting, moving and carrying
  strikes: ["Strike"],
  "starts fights": ["Attack"],
  "strikes first": ["Give Initiative"],
  "moves cards": ["Move"],
  "submerges or burrows": ["Change Region"],
  "carries units": ["Give Cargo"],
  "carries cards": ["Give Equipment", "Raise Equipment"],
  "drops artifacts": ["Take Equipment", "Take Cargo"],

  // Changes to a card
  taps: ["Tap"],
  untaps: ["Untap"],
  disables: ["Disable"],
  silences: ["Silence"],
  "gains control": ["Control"],
  "gives up control": ["Control Source"],
  transforms: ["Transform"],
  "changes form": ["Change Form", "Give Form", "Change Abilities"],
  "changes types": ["Give Type", "Change Type", "Stop Type"],
  floods: ["Flood"],
  "makes land sites": ["Take Water"],
  "changes sites": ["Change Site"],

  // Keywords and abilities
  "gives Ward": ["Give Ward"],
  "breaks Ward": ["Take Ward"],
  "gives Stealth": ["Give Stealth"],
  "removes Stealth": ["Take Stealth"],
  "gives keywords": ["Give Keyword", "Give Range", "Raise Range"],
  "removes keywords": ["Take Keyword"],
  "gives movement": ["Give Movement", "Raise Movement", "Give SelfMovement", "Raise SelfMovement"],
  "gives abilities": ["Give Abilities"],
  "triggers abilities": ["Trigger"],
  "copies spells": ["Copy"],

  // Power, damage and life
  "raises power": ["Raise Power"],
  "lowers power": ["Lower Power"],
  "sets power": ["Change Power"],
  "raises damage": ["Raise Damage"],
  "changes damage": ["Change Damage"],
  "redirects damage": ["Change Damage Selected", "Change Damage Ally"],
  "prevents damage": ["Stop Damage", "Give BearerPrevention", "Give PrintedPrevention"],
  "prevents death": ["Stop Existence"],
  heals: ["Heal"],
  "loses life": ["Lower Life"],
  "changes life totals": [
    "Change Life",
    "Change MaxLife",
    "Change Health",
    "Give DeathsDoor",
    "Take DeathsDoor",
  ],
  "can win the game": ["Give Victory"],
  "can lose you the game": ["Give Victory Opponent"],

  // Costs and chance
  "raises costs": ["Raise CastCost"],
  "lowers costs": ["Lower CastCost", "Change CastCost"],
  "ignores threshold": ["Stop CastThreshold"],
  "provides mana": ["Raise Mana", "Change Mana"],
  "takes mana": ["Lower Mana"],
  "provides threshold": ["Raise Threshold", "Change Threshold Controller"],
  "changes random outcomes": ["Change Random", "Raise Random"],

  // Restrictions
  "limits attacks": ["Stop Attack"],
  "limits defending": ["Stop Defence", "Stop Intercept", "Stop Activation"],
  "limits movement": ["Stop Movement", "Stop SelfMovement", "Stop Location", "Stop Region"],
  "limits draws": ["Stop Spellbook"],
  "limits searching": ["Change Search"],
  "limits targeting": ["Stop Targetable", "Change Targetable"],
  "limits projectiles": ["Stop Projectile"],
  "limits abilities": ["Stop Abilities"],
  "limits disabling": ["Stop Disabled"],
  "limits control": ["Stop Control"],
  "limits site changes": ["Stop Site"],
  "limits mana": ["Stop Mana", "Stop Threshold", "Take Threshold"],
  "limits carrying": ["Stop Equipment", "Stop Cargo"],
  "limits cemeteries": ["Stop Cemetery"],
  "limits life changes": ["Stop Life"],
  "limits untapping": ["Stop Tapped", "Give SkipUntap"],
};

/** Mechanics that `mechanicsOf` names itself, because the action alone does not settle them. */
const otherMechanics = [
  "restricts itself",
  "attaches to units",
  "shuffles into a deck",
  "multiplies damage",
];

/**
 * Actions that get no name. A card that ends, taps or casts itself is running out, paying a cost or
 * being played. A place that one card may enter says more than that other cards can't.
 */
const unnamedActions = [
  "Destroy Source",
  "Kill Source",
  "Banish Realm Source",
  "Tap Source",
  "Tap Secondary",
  "Conjure Source",
  "Take Equipment Source",
  "Give Location Location",
  "Give Abilities Controller",
  "Stop Existence Each",
  "Stop Existence Location",
  "Stop Existence Selected",
];

const mechanicByAction = new Map<string, string | null>([
  ...Object.entries(actionsByMechanic).flatMap(([mechanic, actions]) =>
    actions.map((action): [string, string] => [action, mechanic]),
  ),
  ...unnamedActions.map((action): [string, null] => [action, null]),
]);

const knownMechanics = new Set([...Object.keys(actionsByMechanic), ...otherMechanics].map(fold));

/** `Banish Realm`, or only the verb when it acts on nothing in particular. */
export const actionName = ({ verb, resource }: Action) => (resource ? `${verb} ${resource}` : verb);

const weakensItself = new RegExp(
  "^(Disable|Silence|Give SkipUntap|Take (Stealth|Ward)|" +
    "Stop (Attack|Defence|Intercept|Activation|Movement|SelfMovement|Location|Region|Equipment|Cargo|Tapped))$",
);

interface AbilityContext {
  hook: string;
  text: string;
}

/** The names of the mechanics one action stands for. Usually one, sometimes none. */
export function mechanicsOf(
  action: Action,
  term: Pick<Term, "arg" | "condition">,
  card: Card,
  ability: AbilityContext,
): string[] {
  const name = actionName(action);
  const conditionHas = (pattern: RegExp) => term.condition.some((text) => pattern.test(text));

  // Printed keywords have their own filter. Here, giving means giving to something in the realm.
  if (ability.hook === "Keyword" && /^(Give|Raise) (?!Spellcasting)/.test(name)) return [];
  if (isDrawback(action, conditionHas, ability.hook)) return ["restricts itself"];

  // The engine records some riders as equipment. That they move along is part of being carried.
  if (conditionHas(/^rider follows carrier/)) return [];
  if (name === "Give Equipment") {
    if (conditionHas(/\b(attach|carry|captured)\b.*\bminion/)) return ["carries units"];
    // The same action puts a card into the hands of a unit, as an artifact does when it attaches itself.
    if (card.type === "Artifact" || conditionHas(/\bcarried by\b/)) return ["attaches to units"];
  }

  const mechanic = mainMechanic(action, term, card, ability.hook);
  const found = mechanic ? [mechanic] : [];
  // Where the card comes from is worth finding too.
  if (action.resource === "Cemetery" && ["Summon", "Conjure"].includes(action.verb)) {
    found.push("returns from a cemetery");
  }
  // Lethal damage always kills.
  const lethal =
    (card.type === "Magic" && "lethal" in card.keywords) || /\blethal damage\b/i.test(ability.text);
  if (action.verb === "Damage" && lethal) found.push("kills");
  return found;
}

/** A limit on the card itself is a drawback, unless it only stops others from moving or attacking it. */
function isDrawback(
  action: Action,
  conditionHas: (pattern: RegExp) => boolean,
  hook: string,
): boolean {
  const name = actionName(action);
  if (action.role === "Source") {
    return weakensItself.test(name) && !conditionHas(/forced|immun|immobilize|evad/);
  }
  return action.role === "Controller" && hook === "Static" && /^Stop (Mana|Threshold)$/.test(name);
}

function mainMechanic(
  action: Action,
  term: Pick<Term, "arg">,
  card: Card,
  hook: string,
): string | null | undefined {
  const name = actionName(action);
  const destination = term.arg[1];
  if (name === "Return Realm" && destination !== "Hand") return "shuffles into a deck";
  if (name === "Change Damage" && destination === "Multiply") return "multiplies damage";
  if (hook === "Static" && /^Change (Life|Health)$/.test(name)) return "limits life changes";

  // Entering burrowed is not protection.
  if (hook === "Summon" && name === "Stop Existence") return null;
  if (hook === "Cast") {
    // A spell's own rules are not a gift, and an aura entering the realm is not conjuring another.
    if (["Give Abilities", "Give Spellcasting", "Stop Mana"].includes(name)) return null;
    if (name === "Give Keyword" && action.role === "Source") return null;
    if (action.verb === "Conjure" && card.type !== "Magic") return null;
  }

  for (const key of [`${name} ${action.role}`, name, action.verb]) {
    if (mechanicByAction.has(key)) return mechanicByAction.get(key);
  }
}

/** Whether a mechanic is what somebody searched for. Expects a folded value. */
export function isMechanic(mechanic: string, wanted: string): boolean {
  const name = fold(mechanic);
  // A full name matches only itself.
  if (knownMechanics.has(wanted)) return name === wanted;
  // Otherwise the start of a word is enough: `draw` finds "draws cards" and `carry` finds "carries units".
  const spellings = [
    wanted,
    wanted.replace(/^(stop|prevent|lock|restrict|limit|cap)s?\b|^(can't|cannot|cant)\b/, "limits"),
    wanted.replace(/([^aeiou])y$/, "$1ies"),
  ];
  return spellings.some((spelling) => ` ${name}`.includes(` ${spelling}`));
}

/** Who an effect applies to. */
export const affectedByRole: Record<string, string> = {
  Controller: "you",
  Source: "itself",
  Each: "everyone",
  Any: "anyone",
  Selected: "chosen card",
  Ally: "allies",
  Enemy: "enemies",
  Opponent: "opponent",
  Location: "location",
  Bearer: "bearer",
  Owner: "owner",
  Secondary: "another card",
  Host: "host",
};

/** Names for what test games saw, to match the names above. */
const mechanicByOutcome: Record<string, string> = {
  kill: "kills",
  damage: "deals damage",
  heal: "heals",
  "gain life": "heals",
  banish: "banishes",
  bounce: "returns to hand",
  tuck: "shuffles into a deck",
  steal: "gains control",
  transform: "transforms",
  disable: "disables",
  silence: "silences",
  draw: "draws cards",
  discard: "discards cards",
  mill: "discards from a spellbook",
  "gain Stealth": "gives Stealth",
  "gain Ward": "gives Ward",
  "lower power": "lowers power",
  "raise power": "raises power",
  flood: "floods",
  dry: "makes land sites",
  summon: "summons",
  "replace site": "destroys sites",
  "remove site": "destroys sites",
};

export function outcomeMechanic(what: string, kind: string): string | undefined {
  if (what === "destroy") return kind === "Site" ? "destroys sites" : "destroys";
  return mechanicByOutcome[what];
}
