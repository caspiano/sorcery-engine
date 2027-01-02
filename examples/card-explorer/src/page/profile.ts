import { valuesOf } from "../data/values";
import { numericFields } from "../data/fields";
import type { Row } from "../data/types";
import {
  block,
  type Cells,
  cellKey,
  readChartQuery,
  requireCells,
  toggleCells,
  writeChartQuery,
} from "../search/chart-cells";
import { knowsOwned } from "./catalogue";
import { byId, create, setPressed } from "./dom";
import { fieldName, valueName } from "./field-names";
import { setSelect } from "./select-menu";
import {
  catalogueSpelling,
  readQuery,
  renderPage,
  countRows,
  rowsMatching,
  searchBox,
} from "./state";

/*
 * The shape of the results, above the filters. Bars count the cards for each value of one field. With
 * a second field it is a grid, and brighter cells hold more cards. Clicking or dragging chooses cells
 * to filter on. With Shift, a card has to match the new cells as well as the chosen ones.
 */

const fields = ["cost", "power", "attack", "defense", "element", "elements", "type", "rarity"];
if (knowsOwned) fields.push("owned");

/** Fields whose values have an order of their own, which is not the alphabet. */
const knownOrder: Record<string, string[]> = {
  element: ["Air", "Earth", "Fire", "Water", "None"],
  rarity: ["Ordinary", "Exceptional", "Elite", "Unique"],
};

const storageKey = "card-explorer-axes";
const xMenu = byId<HTMLSelectElement>("profileX");
const yMenu = byId<HTMLSelectElement>("profileY");
const note = byId("profileNote");
const chart = byId("profile");

/** What the chart shows now. */
const drawn = {
  axes: { x: "", y: "" },
  columns: [] as string[],
  /** From the top. Empty for bars. */
  lines: [] as string[],
  rows: [] as Row[],
  groups: [] as Cells[],
  rest: "",
  note: "",
};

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
  setUpDragging();
  byId("profileClear").onclick = () => filterOn([]);
  new ResizeObserver(fitLabels).observe(chart);
  // The fonts of the page arrive after the first drawing, and are wider.
  document.fonts.ready.then(fitLabels);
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
  const axes = { x, y };
  // The chart counts the cards outside its own selection too, so that more can be chosen.
  const { groups, rest } = readChartQuery(searchBox.value, axes, catalogueSpelling);
  const all = rowsMatching(rest);
  const rows = all.filter((row) => valuesOf(row, x).length && (!y || valuesOf(row, y).length));
  const columns = rows.length ? axisOf(rows, x) : [];
  const lines = rows.length && y ? axisOf(rows, y) : [];
  // Numbers go up, as on any chart. Names read from the top.
  if (numericFields.has(y)) lines.reverse();

  const left = all.length - rows.length;
  const names = [x, y].filter(Boolean).map((field) => fieldName(field).toLowerCase());
  const summary = left ? `${left.toLocaleString()} without ${names.join(" and ")}` : "";
  const chosen = new Set(groups.flatMap((group) => [...group])).size;
  const hint = matchMedia("(hover: hover)").matches ? " · Shift-drag to narrow" : "";
  const text = chosen ? `${chosen} chosen${hint}` : summary;
  Object.assign(drawn, { axes, columns, lines, rows, groups, rest, note: text });

  chart.className = y ? "grid" : "curve";
  chart.classList.toggle("chosen", chosen > 0);
  chart.replaceChildren(...(y ? createGrid() : createBars()));
  outlineCells((cell) => cell.ariaPressed === "true");
  fitLabels();
  note.textContent = text;
  byId("profileClear").hidden = !groups.length;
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

function createBars(): HTMLElement[] {
  const { columns, axes } = drawn;
  const counts = countCells();
  const most = Math.max(...counts.values());
  return columns.map((value, column) => {
    const count = counts.get(cellKey(value)) ?? 0;
    const bar = create("i");
    bar.style.setProperty("--h", `${count ? Math.max(2, (tallest * count) / most) : 0}px`);
    const part = createCell(column, 0, count);
    part.append(
      create("span", count || ""),
      bar,
      create("span", valueName(axes.x, value), "label"),
    );
    return part;
  });
}

// Grid

function createGrid(): HTMLElement[] {
  const { columns, lines, axes } = drawn;
  const counts = countCells();
  const most = Math.max(...counts.values());
  chart.style.setProperty("--columns", String(columns.length));
  return [
    ...lines.flatMap((yValue, line) => [
      create("span", valueName(axes.y, yValue), "side"),
      ...columns.map((xValue, column) => {
        const count = counts.get(cellKey(xValue, yValue)) ?? 0;
        const cell = createCell(column, line, count);
        // By area, so four times the cards look four times as much.
        cell.style.setProperty("--share", `${Math.round(100 * Math.sqrt(count / most))}%`);
        return cell;
      }),
    ]),
    create("span"),
    ...columns.map((value) => create("span", valueName(axes.x, value), "label")),
  ];
}

/** Draws one line around cells that touch, and not a box around each. */
function outlineCells(isMarked: (cell: HTMLElement) => boolean) {
  const marked = new Set(cellButtons().filter(isMarked).map(placeOf));
  for (const cell of cellButtons()) {
    const [column, line] = [Number(cell.dataset.column), Number(cell.dataset.line)];
    const isOutlined = marked.has(placeOf(cell));
    cell.classList.toggle("outlined", isOutlined);
    if (!isOutlined) continue;
    // In the order of CSS: top, right, bottom, left.
    const isOpen = [
      `${column},${line - 1}`,
      `${column + 1},${line}`,
      `${column},${line + 1}`,
      `${column - 1},${line}`,
    ].map((place) => marked.has(place));
    cell.style.setProperty("--edges", isOpen.map((open) => (open ? "0" : "1px")).join(" "));
    // Lines go on across the gap to the next cell.
    cell.style.setProperty("--reach", isOpen.map((open) => (open ? "-1px" : "0")).join(" "));
  }
}

const placeOf = ({ dataset }: HTMLElement) => `${dataset.column},${dataset.line}`;
const cellButtons = () => [...chart.querySelectorAll<HTMLElement>("[data-column]")];

// Both

function countCells(): Map<string, number> {
  const { rows, axes } = drawn;
  const counts = new Map<string, number>();
  for (const row of rows) {
    for (const cell of block(valuesOf(row, axes.x), axes.y ? valuesOf(row, axes.y) : [])) {
      counts.set(cell, (counts.get(cell) ?? 0) + 1);
    }
  }
  return counts;
}

/** A bar or a cell of the grid. Empty ones can be dragged over, so they are not really disabled. */
function createCell(column: number, line: number, count: number) {
  const area = { columns: [column, column], lines: [line, line] } as Area;
  const isChosen = isInSelection(area);
  const part = create("button");
  // The pointer is handled for the whole chart. This is for the keyboard.
  part.onclick = ({ detail, shiftKey }) => {
    if (!detail && (count || isChosen)) choose(area, shiftKey);
  };
  setPressed(part, isChosen);
  part.dataset.column = String(column);
  part.dataset.line = String(line);
  if (!count) {
    part.tabIndex = -1;
    part.setAttribute("aria-disabled", "true");
  }
  part.setAttribute("aria-label", describe(area));
  part.onpointerenter = () => (note.textContent = describe(area));
  return part;
}

// Choosing

/** A block of cells, by the first and last column and line. */
interface Area {
  columns: [number, number];
  lines: [number, number];
}

const valuesOfArea = ({ columns, lines }: Area) => ({
  xs: drawn.columns.slice(columns[0], columns[1] + 1),
  ys: drawn.lines.slice(lines[0], lines[1] + 1),
});

function cellsOf(area: Area): Cells {
  const { xs, ys } = valuesOfArea(area);
  return block(xs, ys);
}

/** Whether the first cell of the area is chosen. */
function isInSelection(area: Area): boolean {
  const [cell] = cellsOf(area);
  return drawn.groups.some((group) => group.has(cell));
}

function describe(area: Area): string {
  const { axes, rows } = drawn;
  const { xs, ys } = valuesOfArea(area);
  const found = rows.filter(
    (row) =>
      valuesOf(row, axes.x).some((value) => xs.includes(value)) &&
      (!axes.y || valuesOf(row, axes.y).some((value) => ys.includes(value))),
  );
  const range = (field: string, values: string[]) => {
    const ends = [...new Set([values[0], values.at(-1)!])].map((value) => valueName(field, value));
    if (numericFields.has(field) && Number(values[0]) > Number(values.at(-1))) ends.reverse();
    return `${fieldName(field)} ${ends.join(" to ")}`;
  };
  const where = [range(axes.x, xs), ...(axes.y ? [range(axes.y, ys)] : [])];
  return [countRows(found.length), ...where].join(" · ");
}

function choose(area: Area, narrows: boolean, removes = isInSelection(area)) {
  const { axes, groups, rows } = drawn;
  const cells = cellsOf(area);
  if (!narrows) return filterOn(toggleCells(groups, cells, removes));
  const hasSeveral = (field: string) =>
    !!field && rows.some((row) => valuesOf(row, field).length > 1);
  filterOn(requireCells(groups, cells, { x: hasSeveral(axes.x), y: hasSeveral(axes.y) }));
}

function filterOn(groups: Cells[]) {
  searchBox.value = writeChartQuery({ groups, rest: drawn.rest }, drawn.axes);
  readQuery();
  renderPage();
}

function setUpDragging() {
  let start: { column: number; line: number; removes: boolean } | undefined;
  let area: Area | undefined;

  /** The cell at the pointer, or the nearest one. */
  const cellAt = ({ clientX, clientY }: PointerEvent) => {
    const distance = (cell: HTMLElement) => {
      const { left, right, top, bottom } = cell.getBoundingClientRect();
      const across = Math.max(left - clientX, clientX - right, 0);
      // The space above a short bar belongs to the bar.
      const down = drawn.axes.y ? Math.max(top - clientY, clientY - bottom, 0) : 0;
      return across + down;
    };
    const nearest = cellButtons().reduce((a, b) => (distance(b) < distance(a) ? b : a));
    return { column: Number(nearest.dataset.column), line: Number(nearest.dataset.line) };
  };
  const ordered = (a: number, b: number): [number, number] => (a < b ? [a, b] : [b, a]);
  /** Shows what would be chosen. With Shift that is at most the new area. */
  const showArea = (narrows = false) => {
    for (const cell of cellButtons()) {
      const [column, line] = [Number(cell.dataset.column), Number(cell.dataset.line)];
      const isInside =
        !!area &&
        column >= area.columns[0] &&
        column <= area.columns[1] &&
        line >= area.lines[0] &&
        line <= area.lines[1];
      cell.classList.toggle("dragged", isInside);
    }
    outlineCells((cell) => {
      const isDragged = cell.classList.contains("dragged");
      if (isDragged || (narrows && area)) return isDragged && !start?.removes;
      return cell.ariaPressed === "true";
    });
    note.textContent = area ? describe(area) : drawn.note;
  };
  const stretchTo = (event: PointerEvent) => {
    const { column, line } = cellAt(event);
    area = { columns: ordered(start!.column, column), lines: ordered(start!.line, line) };
    showArea(event.shiftKey);
  };
  const stop = () => {
    start = area = undefined;
    chart.classList.remove("removing");
  };

  chart.onpointerdown = (event) => {
    const isOnLabel = drawn.axes.y && !(event.target as Element).closest("[data-column]");
    if (event.button || isOnLabel || !drawn.columns.length) return;
    const { column, line } = cellAt(event);
    const removes =
      !event.shiftKey && isInSelection({ columns: [column, column], lines: [line, line] });
    start = { column, line, removes };
    chart.classList.toggle("removing", removes);
    chart.setPointerCapture(event.pointerId);
    stretchTo(event);
  };
  chart.onpointermove = (event) => {
    if (start) stretchTo(event);
  };
  chart.onpointerup = (event) => {
    if (!start || !area) return;
    const [chosen, { removes }] = [area, start];
    stop();
    // Nothing is there to find, and a stray click should not empty the results.
    const counts = countCells();
    const hasCards = [...cellsOf(chosen)].some((cell) => counts.has(cell));
    if (hasCards || removes) choose(chosen, event.shiftKey, removes);
    else showArea();
  };
  chart.onpointercancel = () => {
    stop();
    showArea();
  };
  chart.onpointerleave = () => {
    if (!start) note.textContent = drawn.note;
  };
}

// Labels

/** All columns are as wide as each other. If one label is too long for that, all are turned upright. */
function fitLabels() {
  chart.classList.remove("upright");
  const labels = [...chart.querySelectorAll<HTMLElement>(".label")];
  if (!labels.some((label) => label.scrollWidth > label.clientWidth + 2)) return;
  const longest = Math.max(...labels.map((label) => label.scrollWidth));
  chart.style.setProperty("--label", `${longest}px`);
  chart.classList.add("upright");
}
