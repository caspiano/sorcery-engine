import type { Card, Row } from "../data/types";
import { deckParts, formatDecklist, parseDecklist } from "../search/decklist";
import { resetSuggestions } from "./autocomplete";
import { openCard } from "./card-dialog";
import {
  abilityRows,
  cardOf,
  cardRows,
  findCard,
  hasCard,
  hasCollection,
  related,
  rowOf,
} from "./catalogue";
import { renderCurve } from "./curve";
import { button, byId, create, plural } from "./dom";
import { renderPage, searchBox, setQuery, state } from "./state";

/* The shortlist at the bottom of the page. It is stored in this browser only. */

const storageKey = "card-explorer-shortlist";
const note = byId("trayNote");
const pasteBox = byId<HTMLTextAreaElement>("pasteText");
/** What Undo goes back to, after the shortlist was cleared or a list was pasted. */
let previous: Map<string, number> | null = null;

export function setUpShortlist() {
  byId("trayCounters").hidden = !related.duels;
  byId("traySuggest").hidden = !related.with;
  byId("trayCounters").onclick = () => setQuery("counters:picked");
  byId("traySuggest").onclick = () => setQuery("with:picked" + (hasCollection ? " owned>0" : ""));
  byId("trayShow").onclick = () => setQuery("picked>0");
  byId("trayCopy").onclick = copyList;
  byId("trayPaste").onclick = () => showPasteBox(byId("paste").hidden);
  byId("pasteAdd").onclick = addPastedList;
  byId("trayClear").onclick = () => setPicks(new Map(), { undo: state.picks, text: "Cleared" });
  byId("trayUndo").onclick = () => setPicks(previous!);
  // Another tab changed it.
  window.addEventListener("storage", ({ key }) => {
    if (key !== storageKey) return;
    state.picks = readStorage();
    previous = null;
    renderShortlist();
  });
  state.picks = readStorage();
  renderShortlist();
}

function readStorage(): Map<string, number> {
  try {
    const stored: Record<string, unknown> = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
    return new Map(
      Object.entries(stored).filter(
        (entry): entry is [string, number] =>
          hasCard(entry[0]) && Number.isInteger(entry[1]) && Number(entry[1]) > 0,
      ),
    );
  } catch {
    return new Map();
  }
}

function setPicks(
  picks: Map<string, number>,
  { undo = null, text = "" }: { undo?: Map<string, number> | null; text?: string } = {},
) {
  state.picks = picks;
  previous = undo;
  try {
    localStorage.setItem(storageKey, JSON.stringify(Object.fromEntries(picks)));
  } catch {
    text = "This browser is not saving the shortlist";
  }
  renderShortlist(text);
}

// Steppers

/** The − and + buttons beside a card. */
export function createStepper(card: Card) {
  const change = (step: number) => () => {
    const picks = new Map(state.picks);
    const copies = (picks.get(card.name) ?? 0) + step;
    if (copies > 0) picks.set(card.name, copies);
    else picks.delete(card.name);
    setPicks(picks);
  };
  const less = button("−", change(-1));
  less.setAttribute("aria-label", `Remove ${card.name} from the shortlist`);
  const more = button("+", change(1));
  more.setAttribute("aria-label", `Add ${card.name} to the shortlist`);
  const stepper = create("span", null, "step");
  stepper.dataset.pick = card.name;
  stepper.append(less, create("output"), more);
  updateStepper(stepper);
  return stepper;
}

function updateStepper(stepper: HTMLElement) {
  const name = stepper.dataset.pick!;
  const copies = state.picks.get(name) ?? 0;
  const { owned } = cardOf(name);
  const tooMany = owned != null && copies > owned;
  stepper.dataset.n = String(copies);
  stepper.querySelector("button")!.disabled = !copies;
  const output = stepper.querySelector("output")!;
  output.textContent = String(copies);
  output.classList.toggle("over", tooMany);
  output.title = tooMany ? `You own ${owned}` : "";
}

// The panel

function renderShortlist(text = "") {
  for (const row of [...cardRows, ...abilityRows]) {
    row.fields.picked = state.picks.get(row.card.name) ?? 0;
  }
  const picked = [...state.picks].map(([name, count]) => ({ card: cardOf(name), count }));
  const total = picked.reduce((sum, { count }) => sum + count, 0);
  renderSummary(picked, total);
  for (const id of ["traySuggest", "trayCounters", "trayShow", "trayCopy", "trayClear"]) {
    byId<HTMLButtonElement>(id).disabled = !total;
  }
  byId("trayUndo").hidden = !previous;
  note.textContent = text;

  const spells = picked.filter(({ card }) => card.type !== "Site" && card.type !== "Avatar");
  renderCurve(
    byId("trayCurve"),
    spells.map(({ card, count }) => ({ cost: card.cost, count })),
  );
  byId("trayNeeds").textContent = thresholdText(picked.map(({ card }) => card));
  renderList();
  for (const stepper of document.querySelectorAll<HTMLElement>("[data-pick]")) {
    updateStepper(stepper);
  }

  // The results depend on the shortlist only if the query asks for it.
  if (/\bpicked\b/i.test(searchBox.value)) {
    resetSuggestions();
    renderPage();
  }
}

function renderSummary(picked: { card: Card; count: number }[], total: number) {
  const missing = picked.reduce(
    (sum, { card, count }) => sum + Math.max(0, count - (card.owned ?? count)),
    0,
  );
  byId("traySummary").replaceChildren(
    `Shortlist · ${plural(total, "card")}`,
    ...(missing ? [create("span", ` · ${missing} not owned`, "over")] : []),
  );
}

/** The most of each element that any one spell needs. */
function thresholdText(cards: Card[]): string {
  const needs = ["Air", "Earth", "Fire", "Water"]
    .map((element) => {
      const spells = cards.filter((card) => card.type !== "Site");
      const highest = Math.max(0, ...spells.map((card) => card.thresholds[element.toLowerCase()]));
      return highest ? `${element} ${highest}` : "";
    })
    .filter(Boolean);
  return needs.length ? `Highest threshold · ${needs.join(", ")}` : "";
}

/** Rebuilds the list only when its cards change, so repeated clicks keep the keyboard focus. */
function renderList() {
  const list = byId("trayList");
  const names = [...state.picks.keys()].sort((a, b) => a.localeCompare(b));
  const key = JSON.stringify(names);
  if (list.dataset.names === key) return;
  list.dataset.names = key;
  list.replaceChildren(
    ...deckParts.flatMap(({ title, holds }) => {
      const rows = names.map(rowOf).filter((row) => holds(row.card));
      return rows.length ? [create("h3", title), ...rows.map(createLine)] : [];
    }),
  );
}

function createLine(row: Row) {
  const name = button(row.card.name, () => openCard(row));
  name.className = "open";
  const line = create("div", null, "line");
  line.append(name, createStepper(row.card));
  return line;
}

// Copy and paste

function showPasteBox(show: boolean) {
  byId("paste").hidden = !show;
  byId("trayPaste").setAttribute("aria-expanded", String(show));
  if (show) pasteBox.focus();
}

async function copyList() {
  const text = formatDecklist(
    new Map([...state.picks].map(([name, count]) => [cardOf(name), count])),
  );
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
  setPicks(picks, { undo: state.picks, text });
}
