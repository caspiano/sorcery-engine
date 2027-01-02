import type { Entry, FindCard } from "./import";

/*
 * Reads a table of cards from any app. Titles differ and can be missing, so the column of names is
 * the one that holds card names.
 */

const titles = {
  count: /^((total |owned )?(quantity|qty|count|copies|amount)( owned)?|owned|have)$/,
  /** Some exports have a count for each finish instead. */
  finish:
    /^(normal|standard|regular|nonfoil|non-foil|foil|rainbow)( (quantity|qty|count|copies))?$/,
  zone: /^(zone|board|section)$/,
  list: /^(kind|list|folder|binder|portfolio)( (name|type))?$/,
  game: /^(game|category|product line|tcg)$/,
};

/** The rows of a table, or nothing if the text is not one. */
export function readCsv(text: string, find: FindCard): Entry[] | undefined {
  // Excel and Dragon Shield can name the separator in a line of its own.
  const named = /^sep=(.)\r?\n/i.exec(text);
  const source = named ? text.slice(named[0].length) : text;
  const rows = splitCells(source, named?.[1] ?? separatorOf(source)).filter((cells) =>
    cells.some(Boolean),
  );
  const width = Math.max(...rows.map((cells) => cells.length));
  if (width < 2) return undefined;

  const columns = Array.from({ length: width }, (_, at) => at);
  // No title is a number, so a first row with one is already a card.
  const isCount = (cell = "") => /^\d{1,4}$/.test(cell);
  const header = rows[0].some(isCount) ? [] : rows[0].map((title) => title.toLowerCase());
  const titled = (title: RegExp) => columns.filter((at) => title.test(header[at] ?? ""));
  const [countAt] = titled(titles.count);
  const finishes = countAt == null ? titled(titles.finish) : [];
  const nameTitles = titled(/^((card|product|simple) ?name|card|name|title)$/);
  const hasHeader = countAt != null || finishes.length > 0 || nameTitles.length > 0;
  const body = hasHeader ? rows.slice(1) : rows;

  const known = columns.map((at) => body.filter((cells) => find(plainName(cells[at]))).length);
  const nameAt = known.indexOf(Math.max(...known));
  const isTable = known[nameAt] > 0 && (hasHeader || known[nameAt] >= body.length / 2);
  // A table in which every name is wrong is still a table, and its names can be corrected.
  const names = isTable ? nameAt : countAt != null ? nameTitles[0] : undefined;
  if (names == null) return undefined;

  const counts = hasHeader
    ? [countAt ?? finishes].flat()
    : columns.filter((at) => body.every((cells) => isCount(cells[at]))).slice(0, 1);
  const [zoneAt] = titled(titles.zone);
  const [gameAt] = titled(titles.game);
  const listsAt = titled(titles.list);
  return body
    .filter((cells) => !cells[gameAt] || /sorcery/i.test(cells[gameAt]))
    .map((cells) => ({
      name: cells[names] ?? "",
      // Without a count each row is one copy.
      count: counts.length ? counts.reduce((sum, at) => sum + numberIn(cells[at]), 0) : 1,
      zone: cells[zoneAt],
      isWanted: listsAt.some((at) => /^(wish|want)/i.test(cells[at] ?? "")),
    }));
}

/** `2`, `2x` and `2.0` are all two. */
const numberIn = (cell = "") => Number(cell.replace(/\s*[x×]$/i, "") || 0);

/** A printing or a finish can follow the name, as in `Riptide (Beta) [Foil]`. */
export const plainName = (name = "") => name.replace(/(\s*[([][^)\]]*[)\]])+$/, "") || name;

/** The separator that the first line has most of. */
function separatorOf(text: string): string {
  const line = text.replace(/"[^"]*"/g, "").split("\n", 1)[0];
  const uses = (separator: string) => line.split(separator).length;
  return [",", ";", "\t", "|"].reduce((a, b) => (uses(b) > uses(a) ? b : a));
}

function splitCells(text: string, separator: string): string[][] {
  const rows: string[][] = [[]];
  const mark = separator === "|" ? "\\|" : separator;
  const cell = new RegExp(`("(?:[^"]|"")*"|[^${mark}\\r\\n]*)(${mark}|\\r?\\n|$)`, "g");
  for (const [whole, value, end] of text.matchAll(cell)) {
    if (!whole) break;
    const isQuoted = value.startsWith('"');
    rows.at(-1)!.push((isQuoted ? value.slice(1, -1).replaceAll('""', '"') : value).trim());
    if (end.endsWith("\n")) rows.push([]);
  }
  return rows;
}
