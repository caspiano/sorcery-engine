import assert from "node:assert/strict";
import { test } from "bun:test";
import { fold } from "../src/data/names";
import { prepareCard } from "../src/data/prepare";
import type { PageData } from "../src/data/types";
import { createRelatedLookup } from "../src/related";
import { compile } from "../src/search/compile";
import { createSuggester } from "../src/search/suggest";

/* The tests read the data out of a built page, so they check what people get. */

export const pagePath =
  process.env.EXPLORER_PAGE ?? `${import.meta.dir}/../../../target/card-explorer.html`;
const page = await Bun.file(pagePath).text();
const json = page.split('<script id="data" type="application/json">')[1].split("</script>")[0];

export const { cards, related, meta } = JSON.parse(json) as PageData;
// A browser adds what somebody owns. Here it is some of the cards.
cards.forEach((card, index) => (card.owned = index % 3));
export const rows = cards.map(prepareCard);
export const lookup = createRelatedLookup(related, rows);

const rowsByName = new Map(rows.map((row) => [row.card.name, row]));
export const rowOf = (name: string) => rowsByName.get(name)!;
export const cardOf = (name: string) => rowOf(name).card;

/** For tests that need the data of `--extra`. The engine cannot supply it. */
export const testWithExtra = test.skipIf(!related.duels);

export const shortlist = ["Shellycoat", "Sugarplum Pixies"];
const searchOptions = {
  knowsOwned: true,
  relate: (field: string, value: string) => lookup.find(field, value, shortlist).cards,
};

/** The names of the cards a query finds. */
export const search = (query: string) =>
  rows.filter(compile(query, searchOptions)).map((row) => row.card.name);

/** Checks some of the cards a query finds and some it must not find. */
export function checkSearch(query: string, { finds = [], misses = [] }: Examples) {
  const found = search(query);
  for (const name of finds) assert(found.includes(name), `${query} should find ${name}`);
  for (const name of misses) assert(!found.includes(name), `${query} should not find ${name}`);
}
interface Examples {
  finds?: string[];
  misses?: string[];
}

/** The related cards for a typed name or idea. */
export const relatedTo = (field: string, value: string, picks?: string[]) =>
  lookup.find(field, fold(value), picks).cards;

const suggester = createSuggester({
  ...searchOptions,
  cardNames: related.names,
  ideas: lookup.ideasIn,
});
export const suggest = (query: string, caret?: number) => suggester(rows, query, caret);
export const suggestions = (query: string, caret?: number) => suggest(query, caret).items;
