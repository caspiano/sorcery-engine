import { fold } from "./names";

const list = (names: string) => names.trim().split(/\s+/);

export const elements = ["Air", "Earth", "Fire", "Water"];

/** Fields of a card, an ability, and one engine term of an ability. */
export const cardFields = list(`
  name text word type rarity cost power attack defense life element elements air earth fire water
  subtype keyword set hits removes owned in picked
`);
export const abilityFields = list("hook binding checkpoint coverage consumer ability");
export const termFields = list(`
  does to symmetry op arg effect scope role mode branch duration condition layer
  reads payment otherread writes read_at local_read exact_at min max
`);

/** What an effect does, who it applies to and whether it treats both players alike. */
export const effectFields = ["does", "to", "symmetry"];

/** Fields that look up other cards, such as `counters:Cherubim`. */
export const relationFields = ["interacts", "similar", "purpose", "with", "counters"];

/** With a colon these find a value inside a longer one: `condition:water` finds "nearby water". */
export const partialFields = new Set(list("ability name text condition consumer binding effect"));

export const numericFields = new Set(
  list("cost power attack defense life elements air earth fire water owned picked min max"),
);

export const comparisons: Record<string, ((a: number, b: number) => boolean) | undefined> = {
  ">": (a, b) => a > b,
  "<": (a, b) => a < b,
  ">=": (a, b) => a >= b,
  "<=": (a, b) => a <= b,
};

/** Names from older links and other card games still work, but the page uses the wording of the rules. */
export const olderFieldNames: Record<string, string> = {
  affinity: "element",
  color: "elements",
  colors: "elements",
  colour: "elements",
  colours: "elements",
  defence: "defense",
  strength: "power",
  toughness: "defense",
  mana: "cost",
};

const olderMechanics: [RegExp, string][] = [
  [/^mills?\b.*/, "discards from a spellbook"],
  [/^(steals?|takes? control)\b.*/, "gains control"],
  [/^(gains? life|lifegain)$/, "heals"],
  [/^bounces?$/, "returns to hand"],
  [/^dries$/, "makes land sites"],
  [/^gives (mana|threshold)$/, "provides $1"],
  [/^recovers from a cemetery$/, "returns from a cemetery"],
  [/^empties a cemetery$/, "banishes from a cemetery"],
];

/** The engine has several names for some ability timings. Each gets one name here. */
const sameTiming: Record<string, string> = {
  ability: "Activated",
  activate: "Activated",
  activation: "Activated",
  trigger: "Triggered",
  starttrigger: "StartOfTurn",
};

/** Typed names can be any word, also one that every object has, such as "constructor". */
const entryOf = (names: Record<string, string>, name: string) =>
  Object.hasOwn(names, name) ? names[name] : undefined;

export const timingName = (name: string) => entryOf(sameTiming, fold(name)) ?? name;

export const fieldNamed = (name: string) => entryOf(olderFieldNames, name) ?? name;

/** The stored spelling of a typed value. Expects a folded value. */
export function valueNamed(field: string, value: string): string {
  switch (field) {
    case "hook":
      return fold(timingName(value.replaceAll(" ", "")));
    case "symmetry":
      if (/^(a-?s|non|un|one|single)/.test(value)) return "asymmetric";
      if (/^(s[iy]m|both|each|every|all|even|equal)/.test(value)) return "symmetric";
      return value;
    case "element":
      return /^colou?rless$/.test(value) ? "none" : value;
    case "does":
      return olderMechanics.reduce((name, [older, current]) => name.replace(older, current), value);
    default:
      return value;
  }
}
