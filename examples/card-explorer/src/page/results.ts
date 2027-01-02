import { valuesOf } from "../data/values";
import { closestNames, fold } from "../data/names";
import type { Row } from "../data/types";
import { UnknownFieldError } from "../search/compile";
import { splitQuery, togglePart } from "../search/query-text";
import { quote } from "../search/syntax";
import { createResult } from "./card-view";
import { countEffects, createEffect, groupByEffect } from "./effects";
import { findCard, foldedNames, knowsOwned } from "./catalogue";
import { button, byId, countButton, create, plural, createFold, fill } from "./dom";
import { valueName } from "./field-names";
import { fitScore } from "./picks";
import { setSelect } from "./select-menu";
import { narrowBy, rowsMatching, searchBox, setQuery, showsAbilities, state } from "./state";

const list = byId("rows");
const sortMenu = byId<HTMLSelectElement>("sort");
const groupMenu = byId<HTMLSelectElement>("group");

export function setUpResults() {
  // The headings of effects stop right below the controls, which get taller with each filter.
  const controls = byId("controls");
  new ResizeObserver(() =>
    list.style.setProperty("--controls", `${controls.offsetHeight}px`),
  ).observe(controls);
  byId("export").onclick = saveAsJson;
  sortMenu.querySelector<HTMLOptionElement>("[value=owned]")!.hidden = !knowsOwned;
}

/** Sorts the rows in place by the chosen order. Rows without a value go last. */
export function sortRows(rows: Row[]) {
  sortByMenu(rows);
  const { pinned } = state;
  if (!pinned) return;
  const now = rows.indexOf(pinned.row);
  if (now >= 0) rows.splice(now, 1);
  rows.splice(pinned.index, 0, pinned.row);
}

function sortByMenu(rows: Row[]) {
  const sort = sortMenu.value;
  const related = (row: Row) => state.ranking?.cards.get(row.card.name);
  const highestFirst = (value: (row: Row) => number | null) => (a: Row, b: Row) =>
    (value(b) ?? -Infinity) - (value(a) ?? -Infinity) || 0;
  switch (sort) {
    case "name":
      return;
    case "match":
      rows.sort(highestFirst((row) => related(row)?.score ?? 0));
      return;
    case "together":
      rows.sort(highestFirst((row) => related(row)?.players ?? 0));
      return;
    case "fit":
      rows.sort(highestFirst((row) => fitScore(row.card.name)));
      return;
    case "cost":
      rows.sort((a, b) => (a.card.cost ?? Infinity) - (b.card.cost ?? Infinity) || 0);
      return;
    default:
      rows.sort(highestFirst((row) => row.fields[sort] as number | null));
  }
}

export function renderResults(hasError: boolean) {
  const { matches } = state;
  const grouped = groupMenu.value;
  const count = showsAbilities() ? countEffects(matches) : plural(matches.length, "card");
  byId("count").textContent = count;
  document.querySelector("#panels [data-panel=results]")!.textContent = count;
  byId("groupNote").textContent = "";
  list.className = state.view === "images" && !grouped ? "gallery" : "";
  list.replaceChildren();
  if (grouped) showGroups(grouped);
  else showRows(list, matches);
  if (!matches.length && !hasError) list.append(createNothingFound());
}

function showRows(target: HTMLElement, rows: Row[]) {
  if (showsAbilities()) fill(target, groupByEffect(rows), createEffect, 8);
  else fill(target, rows, createResult, Math.max(30, (state.pinned?.index ?? 0) + 20));
}

// Groups

function showGroups(field: string) {
  const { matches } = state;
  const groups = new Map<string | null, Row[]>();
  for (const row of matches) {
    const values = valuesOf(row, field);
    for (const value of values.length ? values : [null]) {
      if (!groups.has(value)) groups.set(value, []);
      groups.get(value)!.push(row);
    }
  }
  const listed = [...groups.values()].reduce((total, rows) => total + rows.length, 0);
  if (listed > matches.length) {
    byId("groupNote").textContent =
      "A result can appear in several groups. The total counts it once.";
  }
  const sorted = [...groups].sort(
    ([a, rowsOfA], [b, rowsOfB]) =>
      rowsOfB.length - rowsOfA.length || String(a).localeCompare(String(b)),
  );
  list.append(...sorted.map(([value, rows]) => createGroup(field, value, rows)));
}

function createGroup(field: string, value: string | null, rows: Row[]) {
  const heading = [
    create("span", value == null ? "No value" : valueName(field, value)),
    create("b", rows.length),
  ];
  const group = createFold(heading, "group", () => {
    const content = create("div");
    showRows(content, rows);
    if (value == null) return [content];
    const filter = button("Filter to this group", () => {
      setSelect("group", "");
      narrowBy(`${field}=${JSON.stringify(value)}`);
    });
    return [filter, content];
  });
  group.style.setProperty("--share", `${(100 * rows.length) / state.matches.length}%`);
  return group;
}

// Problems

/** Offers the cards whose names are spelled most like the search, and what each part of it hides. */
function createNothingFound() {
  const typed = fold(state.filters.text)
    .replace(/^name[:=]/, "")
    .replaceAll('"', "")
    .trim();
  const names = typed
    ? closestNames(typed, foldedNames)
        .slice(0, 5)
        .map((key) => findCard(key)!.name)
    : [];
  const box = create("div", null, "actions");
  box.append(
    create("p", names.length ? "No cards match. Did you mean" : "No cards match this search."),
    ...names.map((name) => button(name, () => setQuery(`name=${quote(name)}`))),
  );

  const query = searchBox.value;
  const parts = new Set(splitQuery(query)?.map((part) => part.text));
  if (parts.size < 2) return box;
  for (const part of parts) {
    const rest = togglePart(query, part);
    const count = rowsMatching(rest).length;
    if (count) box.append(countButton(`Without ${part}`, count, () => setQuery(rest)));
  }
  return box;
}

export function renderError(error: unknown) {
  const box = byId("err");
  box.textContent = error ? (error as Error).message : "";
  if (!(error instanceof UnknownFieldError) || !error.suggestion) return;
  const { field, suggestion } = error;
  const typedField = new RegExp(field.replace(/\W/g, "\\$&") + "(?=\\s*[:=<>])", "i");
  const fix = button(suggestion, () => setQuery(searchBox.value.replace(typedField, suggestion)));
  box.replaceChildren(`Unknown field ${field}. Did you mean `, fix, "?");
}

// Export

function saveAsJson() {
  const results = state.matches.map(({ card, abilities }) =>
    showsAbilities()
      ? { card: card.name, ability: card.abilities.find(({ key }) => key === abilities[0].key) }
      : card,
  );
  const file = new Blob([JSON.stringify(results, null, 2)], { type: "application/json" });
  const link = create("a");
  link.href = URL.createObjectURL(file);
  link.download = showsAbilities() ? "abilities.json" : "cards.json";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 5000);
}
