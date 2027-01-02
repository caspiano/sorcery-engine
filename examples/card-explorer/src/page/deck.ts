import { capitalise } from "../data/names";
import type { Card, Row } from "../data/types";
import type { Synergy } from "../related/synergies";
import { deckParts, formatDecklist } from "../search/decklist";
import { quote } from "../search/syntax";
import { resetSuggestions } from "./autocomplete";
import { openCard } from "./card-dialog";
import {
  abilityRows,
  cardOf,
  cardRows,
  hasCollection,
  related,
  relatedCards,
  rowOf,
} from "./catalogue";
import { renderCurve } from "./curve";
import { button, byId, create, plural, setPressed } from "./dom";
import { setUpImport, showImport } from "./deck-import";
import { renderStrip } from "./deck-strip";
import { valueName } from "./field-names";
import { clearPacked, createPackLine, packedCopies, readPacked } from "./packing";
import {
  copiesNeeded,
  createStepper,
  type DeckCards,
  onPicksChange,
  setPicks,
  setUpPicks,
} from "./picks";
import { setSelect } from "./select-menu";
import { renderPage, searchBox, setQuery, state, valuesOf } from "./state";

/* The deck beside the results: its cards, what they do together, and which of them fit. */

type Tab = "cards" | "abilities" | "synergies";

const view = byId("deckView");
const note = byId("deckNote");
const tabs = [...byId("deckTabs").children] as HTMLButtonElement[];
let tab: Tab = "cards";
/** While packing, the panel is only a list to tick off. */
let packing = false;
/** What Undo goes back to, after the deck was cleared or another one imported. */
let previous: DeckCards | null = null;

export function setUpDeck() {
  byId("deckFit").onclick = showFittingCards;
  byId("deckPartners").hidden = !related.with;
  byId("deckPartners").onclick = () => setQuery("with:deck" + (hasCollection ? " owned>0" : ""));
  byId("deckCounters").hidden = !related.duels;
  byId("deckCounters").onclick = () => setQuery("counters:deck");

  byId("deckCopy").onclick = copyList;
  byId("deckClear").onclick = () =>
    replaceDeck({ picks: new Map(), collection: new Map() }, "Cleared");
  byId("deckUndo").onclick = () => setPicks(previous!);
  for (const button of tabs) {
    button.onclick = () => {
      tab = button.dataset.tab as Tab;
      renderTab();
    };
  }
  byId("deckPack").onclick = () => {
    packing = !packing;
    renderDeck("");
  };
  setUpImport(replaceDeck);
  readPacked();
  onPicksChange(renderDeck);
  setUpPicks();
  setUpToggle();
}

const openKey = "card-explorer-deck-open";

/** On a wide page the deck stays out of the way until somebody opens it. */
function setUpToggle() {
  const toggle = byId("deckToggle");
  const show = (open: boolean) => {
    document.body.classList.toggle("building", open);
    toggle.setAttribute("aria-expanded", String(open));
  };
  toggle.onclick = () => {
    const open = !document.body.classList.contains("building");
    show(open);
    try {
      localStorage.setItem(openKey, String(open));
    } catch {
      // The choice then lasts until the page is closed.
    }
  };
  let wasOpen = true;
  try {
    wasOpen = localStorage.getItem(openKey) !== "false";
  } catch {
    // Without storage there is no saved deck to open either.
  }
  show(state.picks.size + state.collection.size > 0 && wasOpen);
}

/** Changes the whole deck at once, which can be undone. */
function replaceDeck(cards: DeckCards, text: string) {
  const before = { picks: state.picks, collection: state.collection };
  clearPacked();
  setPicks(cards, text);
  previous = before;
  byId("deckUndo").hidden = false;
}

interface Pick {
  row: Row;
  card: Card;
  count: number;
}

const picksIn = (copies: Map<string, number>): Pick[] =>
  [...copies].map(([name, count]) => ({ row: rowOf(name), card: cardOf(name), count }));
const picksInDeck = () => picksIn(state.picks);
const copiesOf = (picks: Pick[]) => picks.reduce((total, { count }) => total + count, 0);

function renderDeck(text: string) {
  for (const row of [...cardRows, ...abilityRows]) {
    const copies = state.picks.get(row.card.name) ?? 0;
    row.fields.picked = copies;
    row.fields.in = copies ? ["deck"] : [];
  }
  previous = null;
  const picks = picksInDeck();
  const total = copiesOf([...picks, ...picksIn(state.collection)]);
  packing &&= total > 0;
  byId("deckPack").textContent = packing ? "Done" : "Pack";
  byId("deck").classList.toggle("packing", packing);

  byId("deckCount").textContent = total ? plural(total, "card") : "Deck";
  for (const button of document.querySelectorAll("#deckToggle, #panels [data-panel=deck]")) {
    button.textContent = total ? `Deck ${total}` : "Deck";
    button.classList.toggle("filled", total > 0);
  }
  const missing = [...new Set([...state.picks.keys(), ...state.collection.keys()])].reduce(
    (sum, name) => sum + Math.max(0, copiesNeeded(name) - (cardOf(name).owned ?? Infinity)),
    0,
  );
  const hint = total ? "" : "Add cards with +, or import a deck.";
  note.textContent = [text, missing && `${missing} not owned`, hint].filter(Boolean).join(" · ");

  for (const strip of document.querySelectorAll<HTMLElement>(".deck-strip")) {
    strip.hidden = !total;
    renderStrip(strip);
  }
  byId("deckBody").hidden = !total;
  byId("deckUndo").hidden = true;
  for (const id of ["deckPack", "deckCopy", "deckClear"]) byId(id).hidden = !total;
  showImport(!total, { focus: false });

  renderCurve(
    byId("deckCurve"),
    picks
      .filter(({ card }) => card.type !== "Site" && card.type !== "Avatar")
      .map(({ card, count }) => ({ cost: card.cost, count })),
  );
  renderElements(picks);
  renderTab();

  const fitOption = document.querySelector<HTMLOptionElement>("#sort [value=fit]")!;
  fitOption.hidden = !total;
  if (!total && fitOption.selected) setSelect("sort", "name");
  // The results depend on the deck only if the query asks for it.
  if (/\bpicked\b|[:=]"?deck\b/i.test(searchBox.value)) {
    resetSuggestions();
    renderPage();
  }
}

const elements = ["Air", "Earth", "Fire", "Water"];
const thresholdOf = (card: Card, element: string) => card.thresholds[element.toLowerCase()] ?? 0;

/** Ranks the cards the deck could cast by what they share with it. */
function showFittingCards() {
  const cards = picksInDeck().map(({ card }) => card);
  const sites = cards.filter((card) => card.type === "Site");
  const unused = elements.filter(
    (element) => !(sites.length ? sites : cards).some((card) => thresholdOf(card, element)),
  );
  const query = ["!in:deck"];
  if (hasCollection) query.push("owned>0");
  if (cards.some((card) => card.type === "Avatar")) query.push("!type:Avatar");
  // Before the first card with an element, every element is still possible.
  if (unused.length < elements.length) query.push(...unused.map((name) => `!element:${name}`));
  setSelect("sort", "fit");
  setQuery(query.join(" "));
}

/** For each element: the most that one spell needs, and how many sites provide it. */
function renderElements(picks: Pick[]) {
  const lines = elements.flatMap((element) => {
    const threshold = ({ card }: Pick) => thresholdOf(card, element);
    const spells = picks.filter((pick) => pick.card.type !== "Site" && threshold(pick));
    const sites = picks.filter((pick) => pick.card.type === "Site" && threshold(pick));
    if (!spells.length && !sites.length) return [];
    const highest = Math.max(0, ...spells.map(threshold));
    const line = create("div");
    line.append(
      create("b", element),
      create("span", highest ? `needs ${highest}` : "not needed"),
      create("span", plural(copiesOf(sites), "site"), highest && !sites.length ? "over" : ""),
    );
    return [line];
  });
  byId("deckElements").replaceChildren(...lines);
}

function renderTab() {
  if (packing) {
    renderCards();
    renderPacked();
    return;
  }
  for (const button of tabs) setPressed(button, button.dataset.tab === tab);
  if (tab === "cards") {
    renderCards();
    return;
  }
  view.dataset.key = "";
  view.replaceChildren(...(tab === "abilities" ? createAbilities() : createSynergies()));
}

// Cards

/** Rebuilds the list only when its cards change, so repeated clicks keep the keyboard focus. */
function renderCards() {
  const sorted = (copies: Map<string, number>) =>
    [...copies.keys()].sort(
      (a, b) => (cardOf(a).cost ?? 0) - (cardOf(b).cost ?? 0) || a.localeCompare(b),
    );
  const names = sorted(state.picks);
  const inCollection = sorted(state.collection).map(rowOf);
  const key = JSON.stringify([packing, names, inCollection.map(({ card }) => card.name)]);
  if (view.dataset.key !== key) {
    view.dataset.key = key;
    counts.clear();
    view.replaceChildren(
      ...deckParts.flatMap(({ title, holds }) => {
        const rows = names.map(rowOf).filter((row) => holds(row.card));
        if (!rows.length) return [];
        return [createHeading("h3", title, holds), ...createLines(rows)];
      }),
      ...(inCollection.length ? [createCollectionHeading()] : []),
      ...inCollection.map((row) => createLine(row, "collection")),
    );
  }
  const picks = picksInDeck();
  const others = view.querySelector("#collectionCount");
  if (others) others.textContent = String(copiesOf(picksIn(state.collection)));
  for (const [count, holds] of counts) {
    count.textContent = String(copiesOf(picks.filter(({ card }) => holds(card))));
  }
}

/** The number in each heading, and the cards it counts. */
const counts = new Map<HTMLElement, (card: Card) => boolean>();

function createHeading(tag: "h3" | "h4", title: string, holds: (card: Card) => boolean) {
  const count = create("small");
  counts.set(count, holds);
  const heading = create(tag, title + " ");
  heading.append(count);
  return heading;
}

function createCollectionHeading() {
  const count = create("small");
  count.id = "collectionCount";
  const heading = create("h3", "Collection ");
  heading.append(count);
  return heading;
}

/** Spells are listed by type. An Atlas has only sites. */
function createLines(rows: Row[]): HTMLElement[] {
  const types = [...new Set(rows.map(({ card }) => card.type))].sort();
  if (types.length < 2) return rows.map((row) => createLine(row));
  return types.flatMap((type) => [
    createHeading("h4", type, (card) => card.type === type),
    ...rows.filter(({ card }) => card.type === type).map((row) => createLine(row)),
  ]);
}

const toPack = ({ card, count }: Omit<Pick, "row">, isInCollection: boolean) => ({
  name: card.name,
  count,
  isInCollection,
});

const renderPacked = () => {
  const picks = picksInDeck();
  const items = [
    ...picks.map((pick) => toPack(pick, false)),
    ...picksIn(state.collection).map((pick) => toPack(pick, true)),
  ];
  const copies = items.reduce((total, { count }) => total + count, 0);
  byId("deckCount").textContent = `Packed ${packedCopies(items)} of ${copies}`;
};

function createLine(row: Row, part: keyof DeckCards = "picks") {
  const { card } = row;
  if (packing) {
    const count = state[part].get(card.name)!;
    return createPackLine(toPack({ card, count }, part === "collection"), renderPacked);
  }
  const name = button(row.card.name, () => openCard(row));
  name.className = "open";
  const line = create("div", null, "pick");
  const cost = create("small", row.card.cost);
  cost.title = "Mana cost";
  line.append(cost, name, createStepper(card, part));
  return line;
}

// Abilities

/** What the deck does, by how many of its cards do it. */
function createAbilities(): HTMLElement[] {
  return [
    create("h3", "What it does"),
    ...createMeters("does"),
    create("h3", "When"),
    ...createMeters("hook"),
    ...createSection("Can remove", createMeters("removes")),
  ];
}

const createSection = (title: string, content: HTMLElement[]) =>
  content.length ? [create("h3", title), ...content] : [];

/** One bar for each value of a field. Choosing one shows its cards. */
function createMeters(field: string): HTMLElement[] {
  const copies = new Map<string, number>();
  for (const { row, count } of picksInDeck()) {
    for (const value of valuesOf(row, field)) {
      if (value !== "-") copies.set(value, (copies.get(value) ?? 0) + count);
    }
  }
  const sorted = [...copies].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  const most = sorted[0]?.[1];
  return sorted.map(([value, count]) => {
    const meter = button("", () => setQuery(`in:deck ${field}=${quote(value)}`));
    meter.className = "meter";
    meter.style.setProperty("--n", `${(100 * count) / most}%`);
    meter.append(create("span", capitalise(valueName(field, value))), create("b", count));
    return meter;
  });
}

// Synergies

function createSynergies(): HTMLElement[] {
  const names = [...state.picks.keys()];
  const found = relatedCards.synergies.within(names);
  const missing = relatedCards.synergies.missing(names);
  if (!found.length && !missing.length) {
    return [create("p", "No card here names something that another one brings.")];
  }
  return [
    ...found.map((synergy) => createSynergy(synergy, `in:deck interacts:${quote(synergy.idea)}`)),
    ...createSection(
      "Named, but not in the deck",
      missing.map((synergy) => createSynergy(synergy, `interacts:${quote(synergy.idea)}`)),
    ),
  ];
}

function createSynergy({ idea, uses, brings }: Synergy, query: string) {
  const title = button(capitalise(idea), () => setQuery(query));
  title.className = "open";
  const box = create("div", null, "synergy");
  box.append(title, createSide("Uses", uses));
  if (brings.length)
    box.append(
      createSide(
        "Brings",
        brings.filter((name) => !uses.includes(name)),
      ),
    );
  return box;
}

function createSide(label: string, names: string[]) {
  const side = create("div");
  side.append(create("small", label));
  for (const name of names) {
    const open = button(name, () => openCard(rowOf(name)));
    open.className = "open";
    side.append(open);
  }
  return side;
}

async function copyList() {
  const byCard = (copies: Map<string, number>) =>
    new Map(picksIn(copies).map(({ card, count }) => [card, count]));
  const text = formatDecklist(byCard(state.picks), byCard(state.collection));
  try {
    await navigator.clipboard.writeText(text);
    note.textContent = "Copied. Paste it into the deck builder.";
  } catch {
    showImport(true, { text });
    note.textContent = "Copy the selected text";
  }
}
