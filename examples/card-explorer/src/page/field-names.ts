import { capitalise, spaced } from "../data/names";
import { hookName } from "../wording";
import { hasCollection, meta } from "./catalogue";
import { byId } from "./dom";

/** The sidebar fields, grouped as its menu shows them. */
const categories: Record<string, string[]> = {
  "What it does": ["does", "to", "symmetry", "removes", "hits"],
  Card: [
    "element",
    "elements",
    "type",
    "subtype",
    "keyword",
    "rarity",
    "set",
    "cost",
    "power",
    "attack",
    "defense",
    "owned",
  ],
  Ability: ["hook", "scope", "role", "checkpoint", "duration", "branch", "mode"],
  Interactions: ["writes", "otherread", "payment", "reads", "effect", "op", "arg"],
  "Engine details": ["layer", "read_at", "exact_at", "binding", "coverage"],
};

const names: Record<string, string> = {
  does: "Mechanic",
  to: "Who is affected",
  symmetry: "Effect symmetry",
  hits: "Can answer",
  removes: "Can remove",
  element: "Element",
  elements: "Number of elements",
  attack: "Attack power",
  defense: "Defense power",
  cost: "Mana cost",
  keyword: "Printed keyword",
  set: "Printing set",
  owned: "Owned copies",
  picked: "Copies in the deck",
  hook: "Ability timing",
  scope: "Where it applies",
  role: "Engine role",
  mode: "Certainty",
  reads: "All reads",
  otherread: "Other reads",
  payment: "Before payment",
  writes: "Writes",
  op: "Operation",
  arg: "Argument",
  effect: "Exact effect",
  read_at: "Read timing",
  exact_at: "Exact timing",
  binding: "Rule binding",
};

const help: Record<string, string> = {
  does: "What the card does, in plain words. Limits are effects that stop or cap something.",
  to: "Who or what an effect applies to. Pair it with a mechanic: does:draws to:opponent.",
  symmetry:
    "Symmetric effects treat both players alike, such as destroying everything. Asymmetric ones help or hurt one player. An effect on a card you choose is neither, and costs do not count. Each effect is judged on its own. Pair it with a mechanic: does:destroys symmetry:symmetric.",
  hits: "What the card can remove, damage or shut down.",
  removes:
    "What the card can kill, damage, destroy, gain control of or move out of the realm. Leaves out cards that only silence, disable or tap.",
  element: "Pick two for cards with both.",
  elements: "How many different elements the card has. Try elements>=2.",
  keyword: "Keywords printed on the card, excluding mentions in rules.",
  power:
    "Printed power. Where attack and defense differ, the rules use their average, rounded down. Try power>=4 or power>cost.",
  hook: "When an ability runs, such as Genesis or Deathrite.",
  scope: "Where the ability applies, such as Here or Adjacent.",
  role: "Who or what the effect applies to.",
  mode: "May means the engine considers it possible. It is not the printed “you may”.",
  reads: "All checks, including the cost to cast.",
  payment: "Checks tagged BeforePayment, including mana and threshold.",
  otherread: "Excludes BeforePayment. Activation costs can still appear.",
  writes: "What the ability changes, such as Water or Location.",
  op: "Broad actions such as Read, Write and ForceStep.",
  effect: "An operation and its arguments, such as Write.Location.Replace.",
  binding: "The engine rule that implements the ability.",
};

export const fieldName = (field: string) => names[field] ?? capitalise(field);
export const fieldHelp = (field: string) => help[field] ?? "";

/** Words for a value of a field. */
export const valueName = (field: string, value: unknown) =>
  field === "hook" ? hookName(String(value)) : plainName(value);

export const plainName = (value: unknown) =>
  value === "Unspecified" ? "No location recorded" : spaced(value);

/** Fills the "Filter by" and "Group by" menus with the fields that have data. */
export function fillFieldMenus() {
  for (const [category, fields] of Object.entries(categories)) {
    const group = document.createElement("optgroup");
    group.label = category;
    group.append(...fields.filter(hasData).map((field) => new Option(fieldName(field), field)));
    byId("facet").append(group);
    byId("group").append(group.cloneNode(true));
  }
}

function hasData(field: string): boolean {
  if (field === "owned") return hasCollection;
  return field === "hits" || field === "removes" ? !!meta.boards : true;
}
