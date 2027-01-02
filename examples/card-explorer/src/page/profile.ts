import { numericFields } from "../data/fields";
import type { Row } from "../data/types";
import { joinFilters } from "../search/query-text";
import { hasCollection } from "./catalogue";
import { button, byId, create, plural, setPressed } from "./dom";
import { fieldName, valueName } from "./field-names";
import { cycleFilter } from "./filters";
import { setSelect } from "./select-menu";
import { rowsMatching, state, valuesOf } from "./state";

/*
 * The shape of the results, above the filters. Bars count the cards for each value of one field. With
 * a second field it is a grid, and brighter cells hold more cards. Each part is also a filter.
 */

const fields = ["cost", "power", "attack", "defense", "element", "elements", "type", "rarity"];
if (hasCollection) fields.push("owned");

/** Fields whose values have an order of their own, which is not the alphabet. */
const knownOrder: Record<string, string[]> = {
  element: ["Air", "Earth", "Fire", "Water", "None"],
  rarity: ["Ordinary", "Exceptional", "Elite", "Unique"],
};

const storageKey = "card-explorer-axes";
const xMenu = byId<HTMLSelectElement>("profileX");
const yMenu = byId<HTMLSelectElement>("profileY");
const note = byId("profileNote");

/** Fills the menus. Has to run before the page replaces them with its own. */
export function fillAxisMenus() {
  const options = () => fields.map((field) => new Option(fieldName(field), field));
  xMenu.append(...options());
  yMenu.append(new Option("Cards", ""), ...options());
}

export function setUpProfile() {
  let [x, y] = ["cost", ""];
  try {
    [x, y] = JSON.parse(localStorage.getItem(storageKey) ?? "") as [string, string];
  } catch {
    // Nothing was saved yet.
  }
  new ResizeObserver(fitLabels).observe(byId("profile"));
  setSelect("profileX", fields.includes(x) ? x : "cost");
  setSelect("profileY", fields.includes(y) ? y : "");
  xMenu.onchange = yMenu.onchange = () => {
    try {
      localStorage.setItem(storageKey, JSON.stringify([xMenu.value, yMenu.value]));
    } catch {
      // The axes then last until the page is closed.
    }
    renderProfile();
  };
}

export function renderProfile() {
  const x = xMenu.value;
  // A field against itself says nothing.
  const y = yMenu.value === x ? "" : yMenu.value;
  const rows = rowsIgnoring([x, y]);
  const placed = rows.filter((row) => valuesOf(row, x).length && (!y || valuesOf(row, y).length));
  const chart = byId("profile");
  chart.className = y ? "grid" : "curve";
  chart.replaceChildren(...(y ? createGrid(placed, x, y) : createBars(placed, x)));
  fitLabels();

  const left = rows.length - placed.length;
  const names = [x, y].filter(Boolean).map((field) => fieldName(field).toLowerCase());
  const summary = left ? `${left.toLocaleString()} without ${names.join(" and ")}` : "";
  note.textContent = summary;
  chart.onpointerleave = () => (note.textContent = summary);
}

/** The results without the filters on these fields, so that the other values can still be chosen. */
function rowsIgnoring(ignored: string[]): Row[] {
  const { selections } = state.filters;
  if (!ignored.some((field) => selections.has(field))) return state.matches;
  const others = [...selections].filter(([field]) => !ignored.includes(field));
  return rowsMatching(joinFilters({ ...state.filters, selections: new Map(others) }));
}

/** The values along an axis. A short range of numbers includes the gaps between them. */
function axisOf(rows: Row[], field: string): string[] {
  const found = new Set(rows.flatMap((row) => valuesOf(row, field)));
  if (knownOrder[field]) return knownOrder[field].filter((value) => found.has(value));
  if (!numericFields.has(field)) return [...found].sort();
  const numbers = [...found].map(Number).sort((a, b) => a - b);
  const [lowest, highest] = [Math.min(0, numbers[0]), numbers.at(-1)!];
  if (!numbers.every(Number.isInteger) || highest - lowest > 12) return numbers.map(String);
  return Array.from({ length: highest - lowest + 1 }, (_, index) => String(lowest + index));
}

// Bars

const tallest = 52;

function createBars(rows: Row[], x: string): HTMLElement[] {
  if (!rows.length) return [];
  const counts = new Map(axisOf(rows, x).map((value) => [value, 0]));
  for (const row of rows) {
    for (const value of valuesOf(row, x)) counts.set(value, counts.get(value)! + 1);
  }
  const most = Math.max(...counts.values());
  return [...counts].map(([value, count]) => {
    const bar = create("i");
    bar.style.setProperty("--h", `${count ? Math.max(2, (tallest * count) / most) : 0}px`);
    const column = createPart([[x, value]], count);
    column.append(create("span", count || ""), bar, create("span", valueName(x, value), "label"));
    return column;
  });
}

// Grid

function createGrid(rows: Row[], x: string, y: string): HTMLElement[] {
  if (!rows.length) return [];
  const columns = axisOf(rows, x);
  // Numbers go up, as on any chart. Names read from the top.
  const lines = axisOf(rows, y);
  if (numericFields.has(y)) lines.reverse();

  const counts = new Map<string, number>();
  const keyOf = (xValue: string, yValue: string) => JSON.stringify([xValue, yValue]);
  for (const row of rows) {
    for (const xValue of valuesOf(row, x)) {
      for (const yValue of valuesOf(row, y)) {
        const key = keyOf(xValue, yValue);
        counts.set(key, (counts.get(key) ?? 0) + 1);
      }
    }
  }
  const most = Math.max(...counts.values());
  byId("profile").style.setProperty("--columns", String(columns.length));
  return [
    ...lines.flatMap((yValue) => [
      create("span", valueName(y, yValue), "side"),
      ...columns.map((xValue) => {
        const count = counts.get(keyOf(xValue, yValue)) ?? 0;
        const values: [string, string][] = [
          [x, xValue],
          [y, yValue],
        ];
        const cell = createPart(values, count);
        // By area, so four times the cards look four times as much.
        cell.style.setProperty("--share", `${Math.round(100 * Math.sqrt(count / most))}%`);
        return cell;
      }),
    ]),
    create("span"),
    ...columns.map((value) => create("span", valueName(x, value), "label")),
  ];
}

// Both

/** All columns are as wide as each other. If one label is too long for that, all are turned upright. */
function fitLabels() {
  const chart = byId("profile");
  chart.classList.remove("upright");
  const labels = [...chart.querySelectorAll<HTMLElement>(".label")];
  if (!labels.some((label) => label.scrollWidth > label.clientWidth)) return;
  const longest = Math.max(...labels.map((label) => label.scrollWidth));
  chart.style.setProperty("--label", `${longest}px`);
  chart.classList.add("upright");
}

/** A bar or a cell. Choosing it filters on its values, and choosing it again takes that back. */
function createPart(values: [field: string, value: string][], count: number) {
  const isIncluded = ([field, value]: [string, string]) =>
    state.filters.selections.get(field)?.values.get(value) === "included";
  const chosen = values.every(isIncluded);
  const part = button("", () => {
    for (const pair of values) {
      if (isIncluded(pair) === chosen) cycleFilter(...pair, ["included"]);
    }
  });
  setPressed(part, chosen);
  const where = values.map(([field, value]) => `${fieldName(field)} ${valueName(field, value)}`);
  const text = `${where.join(" · ")} · ${plural(count, "card")}`;
  part.setAttribute("aria-label", text);
  part.disabled = !count && !chosen;
  part.onpointerenter = () => (note.textContent = text);
  return part;
}
