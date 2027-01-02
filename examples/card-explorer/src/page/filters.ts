import { comparisons, effectFields, fieldNamed, numericFields } from "../data/fields";
import { fold } from "../data/names";
import type { Row } from "../data/types";
import { compile } from "../search/compile";
import { readCells } from "../search/chart-cells";
import {
  type FilterState,
  hasPart,
  joinFilters,
  type QueryPart,
  splitQuery,
  togglePart,
} from "../search/query-text";
import { CURSOR } from "../search/syntax";
import { button, byId, countButton, create, plural } from "./dom";
import { fieldHelp, fieldName, valueName } from "./field-names";
import { setSelect } from "./select-menu";
import {
  applyFilters,
  catalogueSpelling,
  rowNoun,
  rowsMatching,
  searchBox,
  searchOptions,
  setQuery,
  showAlternatives,
  showsAbilities,
  state,
  valuesOf,
} from "./state";

/* The sidebar, the chips above the results and the quick filters. */

const fieldMenu = byId<HTMLSelectElement>("facet");
const groupMenu = byId<HTMLSelectElement>("group");
const valueSearch = byId<HTMLInputElement>("valueSearch");

export function setUpFilters() {
  valueSearch.oninput = renderSidebar;
  showAlternatives.onchange = renderSidebar;
  fieldMenu.onchange = () => {
    showAlternatives.checked = false;
    valueSearch.value = "";
    renderSidebar();
  };
}

/** Moves a value to the next of these states, and back to neutral after the last. */
export function cycleFilter(field: string, value: string, states: FilterState[]) {
  const { selections } = state.filters;
  const selection = selections.get(field) ?? { values: new Map(), matchAll: false };
  const { values } = selection;
  const next = states[states.indexOf(values.get(value)!) + 1];

  // No effect is both symmetric and asymmetric, so one replaces the other.
  if (field === "symmetry" && next === "included" && !showAlternatives.checked) {
    for (const [other, current] of [...values]) if (current === "included") values.delete(other);
  }
  if (next) values.set(value, next);
  else values.delete(value);

  // The sidebar counts cards inside the current results, so a second value narrows them unless
  // alternatives are shown.
  const included = [...values.values()].filter((current) => current === "included").length;
  if (included < 2) selection.matchAll = false;
  else if (included === 2 && next === "included") selection.matchAll = !showAlternatives.checked;

  if (values.size) selections.set(field, selection);
  else {
    showAlternatives.checked = false;
    selections.delete(field);
  }
  applyFilters();
}

// Sidebar

export function renderSidebar() {
  const field = fieldMenu.value;
  const selection = state.filters.selections.get(field);
  byId("fieldHelp").textContent = fieldHelp(field);
  valueSearch.placeholder = `Find ${fieldName(field).toLowerCase()}…`;
  byId("alternatives").hidden = !selection;

  const counts = countValues(field);
  // Selected and excluded values stay reachable even if they have no results.
  for (const value of selection?.values.keys() ?? []) {
    if (!counts.has(value)) counts.set(value, 0);
  }
  const highest = Math.max(1, ...counts.values());
  const wanted = fold(valueSearch.value.trim());

  const rows: HTMLElement[] = [];
  for (const [value, count] of [...counts].sort((a, b) => b[1] - a[1])) {
    const current = selection?.values.get(value);
    if (value === "Unspecified" && !current) continue;
    const name = valueName(field, value);
    if (!fold(`${name} ${value}`).includes(wanted)) continue;
    const row = button("", () => cycleFilter(field, value, ["included", "excluded"]));
    row.dataset.state = current ?? "neutral";
    row.setAttribute(
      "aria-label",
      `${value} · ${count} ${rowNoun()} matches · ${row.dataset.state}`,
    );
    row.append(create("span", name), create("b", count));
    row.style.setProperty("--n", `${(100 * count) / highest}%`);
    rows.push(row);
  }
  byId("facets").replaceChildren(...(rows.length ? rows : [create("small", "No matching values")]));
}

/** How many results have each value. With alternatives shown, the field's own filters don't count. */
function countValues(field: string): Map<string, number> {
  const isFiltered = state.filters.selections.has(field);
  const ignoreField = isFiltered && (showAlternatives.checked || field === "symmetry");
  const query = joinFilters(state.filters, ignoreField ? field : undefined);
  const rows = ignoreField ? rowsMatching(query) : state.matches;
  const values =
    effectFields.includes(field) && rows.length
      ? valuesOnSameEffect(query, field)
      : (row: Row) => valuesOf(row, field);

  const counts = new Map<string, number>();
  for (const row of rows) {
    for (const value of values(row)) counts.set(value, (counts.get(value) ?? 0) + 1);
  }
  return counts;
}

/** Filters on an effect describe one effect together, so this counts what a click would find. */
function valuesOnSameEffect(query: string, field: string) {
  const isBareChoice = query.includes("|") && !state.filters.selections.size;
  let found = new Set<string>();
  const visit = compile(`${isBareChoice ? `(${query})` : query} ${field}:${CURSOR}`, {
    ...searchOptions,
    collect: ({ term }) => {
      for (const value of term![field as "does" | "to" | "symmetry"]) found.add(value);
    },
  });
  return (row: Row) => {
    found = new Set();
    visit(row);
    return found;
  };
}

/** Hides fields that have no values in the results. A filtered field stays, so it can be cleared. */
export function updateFieldMenus() {
  const available = new Set(
    [...fieldMenu.options]
      .map((option) => option.value)
      .filter((field) => state.matches.some((row) => valuesOf(row, field).length)),
  );
  for (const menu of [fieldMenu, groupMenu]) {
    for (const { value, index } of menu.options) {
      const isUsed = !value || available.has(value) || state.filters.selections.has(value);
      menu.options[index].hidden = !isUsed;
    }
    if (!menu.selectedOptions[0]?.hidden || !available.size) continue;
    if (menu === groupMenu) setSelect("group", "");
    else {
      setSelect("facet", [...available][0]);
      valueSearch.value = "";
    }
  }
}

/** Opens the sidebar on the field with the most filters set, if it still has other values to offer. */
export function chooseSidebarField() {
  const busiest = [...state.filters.selections]
    .sort(([, a], [, b]) => b.values.size - a.values.size)
    .find(
      ([field, { values }]) =>
        values.size > 1 || new Set(state.matches.flatMap((row) => valuesOf(row, field))).size > 1,
    );
  setSelect("facet", busiest?.[0] ?? (showsAbilities() ? "hook" : "subtype"));
}

// Chips

/** Shows each filter in the query as a button that removes it. */
export function renderChips() {
  const { filters } = state;
  const chips: HTMLElement[] = [];
  for (const [field, selection] of filters.selections) {
    for (const [value, current] of selection.values) {
      const sign = current === "excluded" ? "≠" : "=";
      const label = `${fieldName(field)} ${sign} ${valueName(field, value)}`;
      const remove = () => {
        selection.values.delete(value);
        if (!selection.values.size) filters.selections.delete(field);
      };
      chips.push(chip(label, current, remove));
    }
  }
  for (const part of splitQuery(filters.text) ?? []) {
    const label = partLabel(part);
    if (!label) continue;
    const remove = () => {
      filters.text = togglePart(filters.text, part.text);
    };
    chips.push(chip(label, "included", remove));
  }
  byId("activeFilters").replaceChildren(...chips);
}

function chip(label: string, current: FilterState, remove: () => void) {
  const element = button(`${label} ×`, () => {
    remove();
    applyFilters();
    (byId("activeFilters").firstChild as HTMLElement | null)?.focus();
  });
  element.dataset.state = current;
  element.setAttribute("aria-label", `Remove ${label}`);
  return element;
}

const comparisonSigns: Record<string, string> = { ">": ">", "<": "<", ">=": "≥", "<=": "≤" };

/** Names a part of the query that the sidebar can't tick: a quick filter, or `power>=3`. */
function partLabel({ tokens, text }: QueryPart): string | undefined {
  const quick = quickFilters.find((filter) => filter.term === text);
  if (quick) return quick.label;
  if (text === "in:deck") return "In the deck";
  if (text === "!in:deck") return "Not in the deck";
  const fields = [
    ...new Set(tokens.filter((_, i) => tokens[i + 1] === ":" || tokens[i + 1] === "=")),
  ];
  if (fields.length === 2) {
    const cells = readCells(text, { x: fields[0], y: fields[1] }, catalogueSpelling);
    if (cells) return `${fields.map(fieldName).join(" and ")} · ${plural(cells.size, "cell")}`;
  }
  const [left, operator, right] = tokens;
  if (tokens.length !== 3 || !(operator in comparisons)) return undefined;
  const other = fieldNamed(fold(right));
  const limit = numericFields.has(other) ? fieldName(other).toLowerCase() : right;
  return `${fieldName(fieldNamed(fold(left)))} ${comparisonSigns[operator]} ${limit}`;
}

// Quick filters

interface QuickFilter {
  label: string;
  term: string;
  title?: string;
  /** The term it replaces, because no effect can be both. */
  replaces?: string;
}

/** Symmetric and Destroys together mean one effect that is both. */
const quickFilters: QuickFilter[] = [
  {
    label: "Symmetric",
    term: "symmetry:symmetric",
    title: "Effects that treat both players alike",
    replaces: "symmetry:asymmetric",
  },
  {
    label: "Asymmetric",
    term: "symmetry:asymmetric",
    title: "Effects that help or hurt one player",
    replaces: "symmetry:symmetric",
  },
  { label: "2+ elements", term: "elements>=2" },
  { label: "Draws cards", term: 'does:"draws cards"' },
  { label: "Deals damage", term: 'does:"deals damage"' },
  { label: "Destroys", term: '(does:destroys | does:"destroys sites")' },
  { label: "Disables", term: "does:disables" },
  {
    label: "Pushes or pulls",
    term: "(op:ForceStep | word:drag | word:drags | word:dragged)",
  },
  { label: "Returns to hand", term: 'does:"returns to hand"' },
  {
    label: "Changes power",
    term: '(does:"raises power" | does:"lowers power" | does:"sets power")',
  },
  { label: "Summons", term: "does:summons" },
  { label: "Changes water sites", term: '(does:floods | does:"makes land sites")' },
  { label: "Provides mana", term: 'does:"provides mana"' },
  { label: "Genesis", term: "hook:Genesis" },
  { label: "Deathrite", term: "hook:Deathrite" },
  { label: "Activated", term: "hook:Activated" },
];

/** Shows the quick filters that would narrow the results. */
export function renderQuickFilters() {
  const query = searchBox.value;
  const found = state.matches.length;
  const buttons: HTMLElement[] = [];
  for (const { label, term, title = "", replaces } of quickFilters) {
    // A filter that is on has a chip instead.
    if (hasPart(query, term)) continue;
    const isSwap = !!replaces && hasPart(query, replaces);
    if (!found && !isSwap) continue;
    const next = togglePart(isSwap ? togglePart(query, replaces) : query, term);
    const count = rowsMatching(next).length;
    // One that every card passes would narrow nothing.
    if (!count || (count === found && !isSwap)) continue;
    const element = countButton(label, count, () => {
      setQuery(next);
      (byId("activeFilters").lastChild as HTMLElement | null)?.focus();
    });
    element.title = title;
    buttons.push(element);
  }
  byId("quick").replaceChildren(create("small", "Narrow to"), ...buttons);
  byId("quick").hidden = !buttons.length;
}
