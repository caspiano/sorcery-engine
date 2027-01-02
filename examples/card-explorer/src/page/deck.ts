import { valuesOf } from "../data/values";
import { capitalise } from "../data/names";
import type { Card } from "../data/types";
import { createExtrasLookup, type Extra } from "../deck/extras";
import type { Synergy } from "../related/synergies";
import { formatDecklist } from "../deck/export";
import type { DeckCards, Pile, Zone } from "../deck/zones";
import { elements } from "../data/fields";
import { quote } from "../search/syntax";
import { resetSuggestions } from "./autocomplete";
import { openCard } from "./card-dialog";
import { cardOf, cardRows, knowsOwned, related, relatedCards, rowOf } from "./catalogue";
import { createThumbnail } from "./card-view";
import { createElementSymbol, createMana } from "./rules-text";
import { problemsOf } from "../deck/rules";
import { renderCurve } from "./curve";
import { button, byId, create, createFold, plural, setPressed } from "./dom";
import { setUpImport, showImport } from "./deck-import";
import { renderStrip } from "./deck-strip";
import { valueName } from "./field-names";
import { setPreview, setUpPreview } from "./card-preview";
import { clearPacked, createTick, packedCopies, readPacked, toPack } from "./packing";
import {
  addTo,
  cardsIn,
  copiesMissing,
  countCopies,
  createStepper,
  onPicksChange,
  type PickedCard,
  setPicks,
  setUpPicks,
  zonesInDeck,
} from "./picks";
import { setSelect } from "./select-menu";
import { renderPage, searchBox, setQuery, state } from "./state";

/* The deck beside the results: its cards, what they do together, and which of them fit. */

type Tab = "cards" | "abilities" | "synergies";

const view = byId("deckView");
const note = byId("deckNote");
const tabs = [...byId("deckTabs").children] as HTMLButtonElement[];
let tab: Tab = "cards";
/** While packing, the list has ticks where it otherwise has − and +. */
let packing = false;
/** What Undo goes back to, after the deck was cleared or another one imported. */
let previous: DeckCards | null = null;

export function setUpDeck() {
  byId("deckFit").onclick = showFittingCards;
  byId("deckPartners").hidden = !related.with;
  byId("deckPartners").onclick = () => setQuery("with:deck" + (knowsOwned ? " owned>0" : ""));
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
    if (packing) tab = "cards";
    renderDeck("");
  };
  byId("addsTo").onclick = () => addTo("picks");
  setUpImport(replaceDeck);
  readPacked();
  setUpPreview();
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

/** Without the Collection. */
const cardsInDeck = () =>
  zonesInDeck().flatMap((zone) => (zone.pile === "picks" ? cardsIn(zone) : []));
const extrasFor = createExtrasLookup(cardRows);

function renderDeck(text: string) {
  previous = null;
  const cards = zonesInDeck().flatMap(cardsIn);
  const total = countCopies(cards);
  packing &&= total > 0;
  setPressed(byId("deckPack"), packing);
  for (const button of document.querySelectorAll("#deckToggle, #panels [data-panel=deck]")) {
    button.textContent = total ? `Deck ${total}` : "Deck";
    button.classList.toggle("filled", total > 0);
  }
  renderAddsTo();

  const missing = copiesMissing();
  const problems = problemsOf(state, cardOf);
  const more = problems.length > 3 && `${problems.length - 3} more`;
  const hint = total ? "" : "Add cards with +, or import a deck.";
  note.textContent = [text, missing && `${missing} not owned`, hint].filter(Boolean).join(" · ");
  byId("deckProblems").textContent = [...problems.slice(0, 3), more].filter(Boolean).join(" · ");

  renderProgress();
  byId("deckBody").hidden = !total;
  byId("deckUndo").hidden = true;
  for (const id of ["deckPack", "deckCopy", "deckClear"]) byId(id).hidden = !total;
  showImport(!total, { focus: false });

  const inDeck = cardsInDeck();
  renderCurve(
    byId("deckCurve"),
    inDeck
      .filter(({ card }) => card.type !== "Site" && card.type !== "Avatar")
      .map(({ card, count }) => ({ cost: card.cost, count })),
  );
  renderElements(inDeck);
  renderTab();

  const fitOption = document.querySelector<HTMLOptionElement>("#sort [value=fit]")!;
  fitOption.hidden = !total;
  if (!total && fitOption.selected) setSelect("sort", "name");
  // The results depend on the deck only if the query or the order asks for it.
  if (fitOption.selected || /\bpicked\b|[:=]\s*"?deck\b/i.test(searchBox.value)) {
    resetSuggestions();
    renderPage();
  }
}

const thresholdOf = (card: Card, element: string) => card.thresholds[element.toLowerCase()] ?? 0;

/** Ranks the cards the deck could cast by what they share with it. */
function showFittingCards() {
  const cards = cardsInDeck().map(({ card }) => card);
  const sites = cards.filter((card) => card.type === "Site");
  const unused = elements.filter(
    (element) => !(sites.length ? sites : cards).some((card) => thresholdOf(card, element)),
  );
  const query = ["!in:deck"];
  if (knowsOwned) query.push("owned>0");
  if (cards.some((card) => card.type === "Avatar")) query.push("!type:Avatar");
  // Before the first card with an element, every element is still possible.
  if (unused.length < elements.length) query.push(...unused.map((name) => `!element:${name}`));
  setSelect("sort", "fit");
  setQuery(query.join(" "));
}

/** For each element: the most that one spell needs, and the sites that provide it. */
function renderElements(picks: PickedCard[]) {
  const lines = elements.flatMap((element) => {
    const threshold = ({ card }: PickedCard) => thresholdOf(card, element);
    const spells = picks.filter((pick) => pick.card.type !== "Site" && threshold(pick));
    const sites = picks.filter((pick) => pick.card.type === "Site" && threshold(pick));
    if (!spells.length && !sites.length) return [];
    const highest = Math.max(0, ...spells.map(threshold));
    // Some sites provide two of an element.
    const provided = sites.reduce((sum, pick) => sum + threshold(pick) * pick.count, 0);
    const symbol = createElementSymbol(element);
    symbol.ariaHidden = "true";
    const name = create("b");
    name.append(symbol, element);
    const line = create("div");
    line.append(
      name,
      create("span", highest ? `spells need ${highest}` : ""),
      create(
        "span",
        sites.length ? plural(countCopies(sites), "site") : "no sites",
        provided < highest ? "over" : "",
      ),
    );
    return [line];
  });
  byId("deckElements").replaceChildren(...lines);
}

/** How far the deck is, or how much of it is packed. */
function renderProgress() {
  const items = zonesInDeck().flatMap((zone) =>
    cardsIn(zone).map((pick) => toPack(pick, zone.pile)),
  );
  const total = items.reduce((sum, { count }) => sum + count, 0);
  const size = total ? plural(total, "card") : "Deck";
  byId("deckCount").textContent = packing ? `Packed ${packedCopies(items)} of ${total}` : size;
  for (const strip of document.querySelectorAll<HTMLElement>(".deck-strip")) {
    // On a phone its place is always there, so the first card does not move the page.
    strip.hidden = !total && !!strip.closest("#deck");
    renderStrip(strip, { packing });
  }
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
  const zones = zonesInDeck()
    .map((zone) => ({ zone, cards: cardsIn(zone).sort(byCost) }))
    .filter(({ zone, cards }) => cards.length || zone.pile === "collection");
  const extras = extrasFor(new Map([...state.collection, ...state.picks]));
  const names = zones.map(({ zone, cards }) => [zone.title, ...cards.map(({ card }) => card.name)]);
  // A tick stands for a number of copies.
  const ticks = packing && zones.map(({ cards }) => cards.map(({ count }) => count));
  const key = JSON.stringify([ticks, names, extras]);
  if (view.dataset.key !== key) {
    view.dataset.key = key;
    counts.clear();
    view.replaceChildren(
      ...zones.flatMap(({ zone, cards }) => [createZoneHeading(zone), ...createLines(zone, cards)]),
      ...(extras.length ? [createExtras(extras)] : []),
    );
  }
  for (const [count, { zone, size }] of counts) {
    const copies = countCopies(cardsIn(zone));
    count.textContent = size ? `${copies} / ${size}` : String(copies);
  }
}

const byCost = (a: PickedCard, b: PickedCard) =>
  (a.card.cost ?? 0) - (b.card.cost ?? 0) || a.card.name.localeCompare(b.card.name);

/** The number in each heading, and the cards it counts. */
const counts = new Map<HTMLElement, { zone: Zone; size?: number }>();

function createHeading(tag: "h3" | "h4", title: string, zone: Zone, size?: number) {
  const count = create("small");
  counts.set(count, { zone, size });
  const heading = create(tag, title + " ");
  heading.append(count);
  return heading;
}

/** The Collection is not in the results by itself, so its heading leads there. */
function createZoneHeading(zone: Zone) {
  const heading = createHeading("h3", zone.title, zone, zone.size);
  if (zone.pile !== "collection" || packing) return heading;
  const add = button("Add", () => {
    addTo("collection");
    setQuery(searchBox.value);
  });
  add.className = "open";
  add.setAttribute("aria-label", "Add cards to the Collection");
  heading.insertBefore(add, heading.lastChild);
  return heading;
}

/** While + is for the Collection, says so above the results. */
function renderAddsTo() {
  const collection = zonesInDeck().find(({ pile }) => pile === "collection")!;
  const copies = countCopies(cardsIn(collection));
  const note = byId("addsTo");
  note.hidden = state.addsTo === "picks";
  note.textContent = `Adding to the Collection · ${copies} / ${collection.size} ×`;
  note.setAttribute("aria-label", "Add to the deck again");
}

/** Tokens and the sites under traps, which are not part of the deck. */
function createExtras(extras: Extra[]) {
  const isOpen = packing || !!view.querySelector('.extras [aria-expanded="true"]');
  const heading = create("h3", "Also bring ");
  heading.append(create("small", extras.length));
  return createFold([heading], "extras", () => extras.map(createExtraLine), { isOpen });
}

function createExtraLine({ name, count, neededBy }: Extra) {
  const why = create("small", `for ${listNames(neededBy)}`);
  why.title = neededBy.join(", ");
  const copies = packing
    ? createTick({ name, count: count ?? 0, pile: "extras" }, renderProgress)
    : create("b", count);
  return createRow(cardOf(name), count, [why, copies]);
}

const listNames = ([first, ...others]: string[]) =>
  others.length ? `${first} and ${others.length} more` : first;

/** Spells are listed by type. The Collection is too short for that. */
function createLines(zone: Zone, cards: PickedCard[]): HTMLElement[] {
  const line = (pick: PickedCard) => createLine(pick, zone.pile);
  const types = [...new Set(cards.map(({ card }) => card.type))].sort();
  if (types.length < 2 || zone.pile === "collection") return cards.map(line);
  return types.flatMap((type) => [
    createHeading("h4", type, { ...zone, holds: (card) => zone.holds(card) && card.type === type }),
    ...cards.filter(({ card }) => card.type === type).map(line),
  ]);
}

function createLine(pick: PickedCard, pile: Pile) {
  const { card, count } = pick;
  const cost = card.cost == null ? create("span") : createMana(String(card.cost));
  if (packing)
    return createRow(card, count, [cost, createTick(toPack(pick, pile), renderProgress)]);
  return createRow(card, null, [cost, createStepper(card, pile)]);
}

/** The art and name of a card, and what belongs to it. While packing, the name ticks it off too. */
function createRow(card: Card, copies: number | null, content: HTMLElement[]) {
  const row = rowOf(card.name);
  const thumbnail = createThumbnail(row);
  const name = packing ? create("span", card.name) : button(card.name, () => openCard(row));
  name.classList.add("open");
  const line = create(packing ? "label" : "div", null, "pick");
  setPreview(line, card, copies);
  line.append(thumbnail, name, ...content);
  // By itself a label belongs to its first control, which is the art.
  if (line instanceof HTMLLabelElement) line.htmlFor = line.querySelector("input")!.id;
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
  for (const { row, count } of cardsInDeck()) {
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
  const byCard = (pile: Pile) =>
    new Map([...state[pile]].map(([name, count]) => [cardOf(name), count]));
  const text = formatDecklist({ picks: byCard("picks"), collection: byCard("collection") });
  try {
    await navigator.clipboard.writeText(text);
    note.textContent = "Copied. Paste it into the deck builder.";
  } catch {
    showImport(true, { text });
    note.textContent = "Copy the selected text";
  }
}
