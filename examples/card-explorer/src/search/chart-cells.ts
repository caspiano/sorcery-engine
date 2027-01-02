import { fieldTerm, readChoices, splitQuery, type SpellingOf } from "./query-text";

/**
 * What somebody chose in the chart, as a query and back. A cell is a value of x with a value of y, or
 * only a value of x in a chart of bars. A card matches a group if it is in any of its cells, and it
 * has to match every group.
 */

export interface Axes {
  x: string;
  /** Empty for bars. */
  y: string;
}

/** The cells of a group, as written by `cellKey`. */
export type Cells = Set<string>;

export interface ChartQuery {
  groups: Cells[];
  /** The query without the filters that the chart stands for. */
  rest: string;
}

export const cellKey = (x: string, y = "") => JSON.stringify([x, y]);
const valuesIn = (cell: string) => JSON.parse(cell) as [x: string, y: string];

/** Every cell with one of these values of x and one of these values of y. */
export const block = (xs: string[], ys: string[]): Cells =>
  new Set(xs.flatMap((x) => (ys.length ? ys : [""]).map((y) => cellKey(x, y))));

// Writing

export function writeChartQuery({ groups, rest }: ChartQuery, axes: Axes): string {
  const parts = groups.filter((cells) => cells.size).flatMap((cells) => writeGroup(cells, axes));
  const typed = rest.trim();
  if (typed && parts.length) parts.unshift(splitQuery(typed) ? typed : `(${typed})`);
  return parts.length ? [...new Set(parts)].join(" ") : rest;
}

/** The values of x that have the same values of y, together. */
export function blocksOf(cells: Cells): { xs: string[]; ys: string[] }[] {
  const columns = new Map<string, string[]>();
  for (const [xValue, yValue] of [...cells].map(valuesIn)) {
    columns.set(xValue, [...(columns.get(xValue) ?? []), yValue]);
  }
  const blocks = new Map<string, { xs: string[]; ys: string[] }>();
  for (const [xValue, ys] of columns) {
    const key = JSON.stringify([...ys].sort());
    if (!blocks.has(key)) blocks.set(key, { xs: [], ys });
    blocks.get(key)!.xs.push(xValue);
  }
  return [...blocks.values()];
}

/** One block becomes ordinary filters, which the sidebar can show. Other shapes need one group. */
function writeGroup(cells: Cells, { x, y }: Axes): string[] {
  const blocks = blocksOf(cells);
  if (!y) return [anyOf(x, blocks[0].xs)];
  const written = blocks.map(({ xs, ys }) => [anyOf(x, xs), anyOf(y, ys)]);
  if (written.length === 1) return written[0];
  return [`(${written.map((parts) => parts.join(" ")).join(" | ")})`];
}

function anyOf(field: string, values: string[]): string {
  const terms = values.map((value) => fieldTerm(field, value));
  return terms.length === 1 ? terms[0] : `(${terms.join(" | ")})`;
}

// Reading

export function readChartQuery(query: string, { x, y }: Axes, spellingOf: SpellingOf): ChartQuery {
  const parts = splitQuery(query);
  if (!parts) return { groups: [], rest: query };
  const groups: Cells[] = [];
  const rest: string[] = [];
  const chosen: Record<string, string[][]> = { [x]: [], [y]: [] };
  for (const { tokens, text } of parts) {
    const choices = readChoices(tokens, spellingOf);
    const field = choices?.[0].field;
    if (choices && field && field in chosen && choices.every((choice) => choice.field === field)) {
      chosen[field].push(choices.map(({ value }) => value));
      continue;
    }
    const cells = y ? readCells(text, { x, y }, spellingOf) : null;
    if (cells) groups.push(cells);
    else rest.push(text);
  }

  const [xs, ys] = [chosen[x], y ? chosen[y] : []];
  if (!y) groups.push(...xs.map((values) => block(values, [])));
  else if (xs.length && ys.length) {
    // `element:air element:water cost:2` is two groups with the same cost.
    for (let i = 0; i < Math.max(xs.length, ys.length); i++) {
      groups.push(block(xs[i] ?? xs.at(-1)!, ys[i] ?? ys.at(-1)!));
    }
  }
  return { groups, rest: rest.join(" ") };
}

/** Reads `(cost:1 power:2 | (cost:3 | cost:4) power:5)`. Returns null for anything else. */
export function readCells(text: string, { x, y }: Axes, spellingOf: SpellingOf): Cells | null {
  if (!text.startsWith("(") || !text.endsWith(")")) return null;
  const cells: Cells = new Set();
  for (const alternative of splitAlternatives(text.slice(1, -1))) {
    const parts = splitQuery(alternative);
    if (parts?.length !== 2) return null;
    const values = new Map<string, string[]>();
    for (const { tokens } of parts) {
      const choices = readChoices(tokens, spellingOf);
      const field = choices?.[0].field;
      if (!choices || !choices.every((choice) => choice.field === field)) return null;
      values.set(
        field!,
        choices.map(({ value }) => value),
      );
    }
    const [xs, ys] = [values.get(x), values.get(y)];
    if (!xs || !ys) return null;
    for (const cell of block(xs, ys)) cells.add(cell);
  }
  return cells;
}

/** Splits at each `|` that is outside brackets and quotes. */
function splitAlternatives(text: string): string[] {
  const found = [""];
  let depth = 0;
  for (const piece of text.match(/"(?:\\.|[^"\\])*"|[^"]/gsu) ?? []) {
    if (piece === "(") depth++;
    if (piece === ")") depth--;
    if (piece === "|" && !depth) found.push("");
    else found[found.length - 1] += piece;
  }
  return found;
}

// Changing

const without = (group: Cells, cells: Cells): Cells =>
  new Set([...group].filter((cell) => !cells.has(cell)));

/** Adds the cells to the last group, or takes them out of every group. */
export function toggleCells(groups: Cells[], cells: Cells, remove: boolean): Cells[] {
  if (remove) return groups.map((group) => without(group, cells)).filter((group) => group.size);
  return [...groups.slice(0, -1), new Set([...(groups.at(-1) ?? []), ...cells])];
}

/**
 * Keeps only the cards that match these cells as well. A card can have several elements, so those are
 * all required. It has one cost, so for such fields only the cells in both are left.
 */
export function requireCells(
  groups: Cells[],
  cells: Cells,
  hasSeveral: { x: boolean; y: boolean },
): Cells[] {
  if (!hasSeveral.x && !hasSeveral.y) {
    if (!groups.length) return [cells];
    const both = groups.map((group) => new Set([...group].filter((cell) => cells.has(cell))));
    return both.every((group) => group.size) ? both : groups;
  }
  const required = new Map<string, Cells>();
  for (const cell of cells) {
    const [x, y] = valuesIn(cell);
    const key = JSON.stringify([hasSeveral.x && x, hasSeveral.y && y]);
    if (!required.has(key)) required.set(key, new Set());
    required.get(key)!.add(cell);
  }
  return [...groups, ...required.values()];
}
