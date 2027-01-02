import { abilityFields, cardFields, effectFields } from "../data/fields";
import { fold } from "../data/names";
import type { Row } from "../data/types";
import type { RelatedCards } from "../related/types";
import { compile } from "../search/compile";
import { addPart, type Filters, joinFilters, readFilters } from "../search/query-text";
import { abilityRows, cardRows, hasCollection, relatedCards } from "./catalogue";
import { byId, plural } from "./dom";

export type View = "cards" | "images" | "abilities";

export interface Ranking extends RelatedCards {
  field: string;
  value: string;
  /** The term in the query, such as `counters:Cherubim`. */
  text: string;
  /** The card it is about, if it names one. */
  name: string | null;
}

/** What the page shows. The query text is kept in the search box. */
export const state = {
  view: "cards" as View,
  filters: { text: "", selections: new Map() } as Filters,
  matches: [] as Row[],
  /** Set while the query has a related-card term, which then orders the results. */
  ranking: null as Ranking | null,
  /** The deck: card name to copies. */
  picks: new Map<string, number>(),
  /** The cards outside the deck that some cards can bring in. */
  collection: new Map<string, number>(),
};

export const searchBox = byId<HTMLInputElement>("q");
export const showAlternatives = byId<HTMLInputElement>("broaden");

let render = () => {};
export function onRender(callback: () => void) {
  render = callback;
}
export const renderPage = () => render();

let showResults = () => {};
/** Called when a button elsewhere on the page starts a search. */
export function onSearch(callback: () => void) {
  showResults = callback;
}

export const showsAbilities = () => state.view === "abilities";
export const visibleRows = () => (showsAbilities() ? abilityRows : cardRows);
export const countRows = (count: number) =>
  showsAbilities() ? plural(count, "ability", "abilities") : plural(count, "card");
export const rowNoun = () => (showsAbilities() ? "ability" : "card");

export const searchOptions = {
  hasCollection,
  relate: (field: string, value: string) =>
    relatedCards.find(field, value, [...state.picks.keys()]).cards,
};

/** The rows that a query finds in the current view. */
export const rowsMatching = (query: string) => visibleRows().filter(compile(query, searchOptions));

/** Replaces the query and shows its results. */
export function setQuery(query: string) {
  searchBox.value = query;
  readQuery();
  render();
  showResults();
}

/** Narrows the current query by one more term. */
export const narrowBy = (term: string) => setQuery(addPart(searchBox.value, term));

/** Reads the filters back out of the search box. */
export function readQuery() {
  state.filters = readFilters(searchBox.value, sidebarSpelling);
  showAlternatives.checked = false;
}

/** Writes changed filters to the search box. */
export function applyFilters() {
  searchBox.value = joinFilters(state.filters);
  render();
}

/** The values a row has for a field. Mechanics include what test games saw. */
export function valuesOf(row: Row, field: string): string[] {
  const values = allValues(row, field)
    .flat()
    .filter((value) => value != null);
  return [...new Set(values.map(String))];
}

function allValues({ fields, abilities, seen }: Row, field: string): unknown[] {
  if (cardFields.includes(field)) return [fields[field]];
  const read = (holder: object) => (holder as Record<string, unknown>)[field];
  if (abilityFields.includes(field)) return abilities.map(read);
  const groups = effectFields.includes(field) ? [...abilities, ...seen] : abilities;
  return groups.flatMap((group) => group.terms.map(read));
}

const spellings = new Map<string, Map<string, string>>();

/** The catalogue's spelling of a folded value, for fields that the sidebar offers. */
function sidebarSpelling(field: string, value: string): string | undefined {
  const { options } = byId<HTMLSelectElement>("facet");
  const isOffered = [...options].some((option) => option.value === field);
  return isOffered ? catalogueSpelling(field, value) : undefined;
}

export function catalogueSpelling(field: string, value: string): string | undefined {
  if (!spellings.has(field)) {
    const values = cardRows.flatMap((row) => valuesOf(row, field));
    spellings.set(field, new Map(values.map((name) => [fold(name), name])));
  }
  return spellings.get(field)!.get(value);
}
