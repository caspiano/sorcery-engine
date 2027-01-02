import type { Row } from "../data/types";
import { createSpelling } from "../data/values";
import type { Copies, Pile } from "../deck/zones";
import type { RelatedCards } from "../related/types";
import { compile } from "../search/compile";
import { addPart, type Filters, joinFilters, readFilters } from "../search/query-text";
import { abilityRows, cardRows, knowsOwned, relatedCards } from "./catalogue";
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

export const catalogueSpelling = createSpelling(cardRows);

/** What the page shows. The query text is kept in the search box. */
export const state = {
  view: "cards" as View,
  filters: { text: "", selections: new Map() } as Filters,
  matches: [] as Row[],
  /** Set while the query has a related-card term, which then orders the results. */
  ranking: null as Ranking | null,
  /** The deck: card name to copies. */
  picks: new Map() as Copies,
  /** The cards outside the deck that some cards can bring in. */
  collection: new Map() as Copies,
  /** Where + puts a card in the results. */
  addsTo: "picks" as Pile,
  /** The card somebody is adding. It keeps its place, also if the order or the results change. */
  pinned: null as { row: Row; index: number } | null,
};

export const searchBox = byId<HTMLInputElement>("q");
export const showAlternatives = byId<HTMLInputElement>("broaden");

let render = () => {};
export function onRender(callback: () => void) {
  render = callback;
}
export const renderPage = () => render();

const searchStarted: (() => void)[] = [];
/** Called when a button elsewhere on the page starts a search, so that its results come into view. */
export const onSearch = (callback: () => void) => searchStarted.push(callback);

export const showsAbilities = () => state.view === "abilities";
export const visibleRows = () => (showsAbilities() ? abilityRows : cardRows);
export const countRows = (count: number) =>
  showsAbilities() ? plural(count, "ability", "abilities") : plural(count, "card");
export const rowNoun = () => (showsAbilities() ? "ability" : "card");

export const searchOptions = {
  knowsOwned,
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
  for (const callback of searchStarted) callback();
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

/** The catalogue's spelling of a folded value, for fields that the sidebar offers. */
function sidebarSpelling(field: string, value: string): string | undefined {
  const { options } = byId<HTMLSelectElement>("facet");
  const isOffered = [...options].some((option) => option.value === field);
  return isOffered ? catalogueSpelling(field, value) : undefined;
}
