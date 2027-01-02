import { capitalise } from "../data/names";
import type { Card, Row } from "../data/types";
import type { Synergy } from "../related/synergies";
import { deckParts, formatDecklist, parseDecklist } from "../search/decklist";
import { quote } from "../search/syntax";
import { resetSuggestions } from "./autocomplete";
import { openCard } from "./card-dialog";
import {
  abilityRows,
  cardOf,
  cardRows,
  findCard,
  hasCollection,
  related,
  relatedCards,
  rowOf,
} from "./catalogue";
import { renderCurve } from "./curve";
import { button, byId, create, plural, setPressed } from "./dom";
import { valueName } from "./field-names";
import { createStepper, onPicksChange, setPicks, setUpPicks } from "./picks";
import { setSelect } from "./select-menu";
import { renderPage, searchBox, setQuery, state, valuesOf } from "./state";

/* The deck beside the results: its cards, what they do together, and which of them fit. */

type Tab = "cards" | "abilities" | "synergies";

const view = byId("deckView");
const note = byId("deckNote");
const pasteBox = byId<HTMLTextAreaElement>("pasteText");
const tabs = [...byId("deckTabs").children] as HTMLButtonElement[];
let tab: Tab = "cards";
/** What Undo goes back to, after the deck was cleared or a list was pasted. */
let previous: Map<string, number> | null = null;

export function setUpDeck() {
  byId("deckFit").onclick = showFittingCards;
  byId("deckPartners").hidden = !related.with;
  byId("deckPartners").onclick = () => setQuery("with:picked" + (hasCollection ? " owned>0" : ""));
  byId("deckCounters").hidden = !related.duels;
  byId("deckCounters").onclick = () => setQuery("counters:picked");

  byId("deckCopy").onclick = copyList;
  byId("deckPaste").onclick = () => showPasteBox(byId("paste").hidden);
  byId("pasteAdd").onclick = addPastedList;
  byId("deckClear").onclick = () => replaceDeck(new Map(), "Cleared");
  byId("deckUndo").onclick = () => setPicks(previous!);
  for (const button of tabs) {
    button.onclick = () => {
      tab = button.dataset.tab as Tab;
      renderTab();
    };
  }
  onPicksChange(renderDeck);
  setUpPicks();
}

/** Changes the whole deck at once, which can be undone. */
function replaceDeck(picks: Map<string, number>, text: string) {
  const before = state.picks;
  setPicks(picks, text);
  previous = before;
  byId("deckUndo").hidden = false;
}

interface Pick {
  row: Row;
  card: Card;
  count: number;
}

const picksInDeck = (): Pick[] =>
  [...state.picks].map(([name, count]) => ({ row: rowOf(name), card: cardOf(name), count }));
const copiesOf = (picks: Pick[]) => picks.reduce((total, { count }) => total + count, 0);

function renderDeck(text: string) {
  for (const row of [...cardRows, ...abilityRows]) {
    row.fields.picked = state.picks.get(row.card.name) ?? 0;
  }
  previous = null;
  const picks = picksInDeck();
  const total = copiesOf(picks);

  byId("deckCount").textContent = total ? `Deck · ${plural(total, "card")}` : "Deck";
  const panelButton = document.querySelector("#panels [data-panel=deck]")!;
  panelButton.textContent = total ? `Deck ${total}` : "Deck";
  const missing = picks.reduce(
    (sum, { card, count }) => sum + Math.max(0, count - (card.owned ?? count)),
    0,
  );
  const hint = total ? "" : "Add cards with + or paste a list.";
  note.textContent = [text, missing && `${missing} not owned`, hint].filter(Boolean).join(" · ");

  byId("deckBody").hidden = !total;
  byId("deckUndo").hidden = true;
  byId("deckCopy").hidden = byId("deckClear").hidden = !total;
  if (!total) showPasteBox(true, { focus: false });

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
  if (/\bpicked\b/i.test(searchBox.value)) {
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
  const query = ["picked:0"];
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
  const names = [...state.picks.keys()].sort((a, b) => a.localeCompare(b));
  const key = JSON.stringify(names);
  if (view.dataset.key !== key) {
    view.dataset.key = key;
    view.replaceChildren(
      ...deckParts.flatMap(({ title, holds }) => {
        const rows = names.map(rowOf).filter((row) => holds(row.card));
        if (!rows.length) return [];
        const heading = create("h3", title + " ");
        heading.append(create("small"));
        heading.dataset.part = title;
        return [heading, ...rows.map(createLine)];
      }),
    );
  }
  for (const { title, holds } of deckParts) {
    const count = view.querySelector(`[data-part="${title}"] small`);
    if (count)
      count.textContent = String(copiesOf(picksInDeck().filter(({ card }) => holds(card))));
  }
}

function createLine(row: Row) {
  const name = button(row.card.name, () => openCard(row));
  name.className = "open";
  const line = create("div", null, "line");
  line.append(name, createStepper(row.card));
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
    const meter = button("", () => setQuery(`picked>0 ${field}=${quote(value)}`));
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
    ...found.map((synergy) => createSynergy(synergy, `picked>0 interacts:${quote(synergy.idea)}`)),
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

// Copy and paste

function showPasteBox(show: boolean, { focus = true } = {}) {
  byId("paste").hidden = !show;
  byId("deckPaste").setAttribute("aria-expanded", String(show));
  if (show && focus) pasteBox.focus();
}

async function copyList() {
  const text = formatDecklist(new Map(picksInDeck().map(({ card, count }) => [card, count])));
  try {
    await navigator.clipboard.writeText(text);
    note.textContent = "Copied. Paste it into the deck builder.";
  } catch {
    showPasteBox(true);
    pasteBox.value = text;
    pasteBox.select();
    note.textContent = "Copy the selected text";
  }
}

function addPastedList() {
  const { copies, unknown, skipped } = parseDecklist(pasteBox.value, findCard);
  const picks = new Map(state.picks);
  let added = 0;
  for (const [{ name }, count] of copies) {
    picks.set(name, (picks.get(name) ?? 0) + count);
    added += count;
  }
  const text = [
    `${added} added`,
    skipped && `${skipped} Collection or Maybe cards left out`,
    unknown.length && `Not found: ${unknown.join(", ")}`,
  ]
    .filter(Boolean)
    .join(" · ");
  if (!added) {
    note.textContent = text;
    return;
  }
  pasteBox.value = unknown.join("\n");
  replaceDeck(picks, text);
  if (!unknown.length) showPasteBox(false);
}
