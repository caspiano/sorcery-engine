import { capitalise, spaced } from "../data/names";
import { hookName } from "../wording";
import { knowsOwned, meta } from "./catalogue";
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

export const fieldName = (field: string) => names[field] ?? capitalise(field);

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
  if (field === "owned") return knowsOwned;
  return field === "hits" || field === "removes" ? !!meta.boards : true;
}
