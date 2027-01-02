import { capitalise } from "../data/names";
import type { Card } from "../data/types";
import type { Synergy } from "../related/synergies";
import { cardOf, hasCard, relatedCards } from "./catalogue";
import { button, create } from "./dom";
import { state } from "./state";

/* The cards of the deck, and what the results show about them. Kept in this browser only. */

/** The deck itself, or the Collection beside it. */
type Part = "picks" | "collection";
const storageKeys = { picks: "card-explorer-deck", collection: "card-explorer-collection" };
/** The ideas in the deck, for telling which other cards fit. */
let deckIdeas: Synergy[] = [];

let change = (_note: string) => {};
/** Called after the deck changed, with a note for the reader. */
export function onPicksChange(callback: (note: string) => void) {
  change = callback;
}

/** Reads the saved deck, and follows changes made in other tabs. */
export function setUpPicks() {
  const restore = () => {
    state.picks = readStorage(storageKeys.picks);
    state.collection = readStorage(storageKeys.collection);
    announce("");
  };
  window.addEventListener("storage", ({ key }) => {
    if (Object.values(storageKeys).includes(key!)) restore();
  });
  restore();
}

function readStorage(key: string): Map<string, number> {
  try {
    const stored: Record<string, unknown> = JSON.parse(localStorage.getItem(key) ?? "{}");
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

export type DeckCards = Pick<typeof state, Part>;

/** Changes the parts of the deck that are given. */
export function setPicks(cards: Partial<DeckCards>, note = "") {
  Object.assign(state, cards);
  try {
    for (const part of ["collection", "picks"] as const) {
      localStorage.setItem(storageKeys[part], JSON.stringify(Object.fromEntries(state[part])));
    }
  } catch {
    note = "This browser is not saving the deck";
  }
  announce(note);
}

function announce(note: string) {
  deckIdeas = relatedCards.synergies.gather([...state.picks.keys()]);
  change(note);
  for (const stepper of document.querySelectorAll<HTMLElement>("[data-pick]")) {
    updateStepper(stepper);
  }
  for (const fit of document.querySelectorAll<HTMLElement>("[data-fit]")) updateFitNote(fit);
}

// Copies

/** The − and + buttons beside a card. */
export function createStepper(card: Card, part: Part = "picks") {
  const add = (copies: number) => () => {
    const picks = new Map(state[part]);
    const total = (picks.get(card.name) ?? 0) + copies;
    if (total > 0) picks.set(card.name, total);
    else picks.delete(card.name);
    setPicks({ [part]: picks });
  };
  const where = part === "picks" ? "deck" : "Collection";
  const less = button("−", add(-1));
  less.setAttribute("aria-label", `Remove ${card.name} from the ${where}`);
  const more = button("+", add(1));
  more.setAttribute("aria-label", `Add ${card.name} to the ${where}`);
  const stepper = create("span", null, "step");
  stepper.dataset.pick = card.name;
  stepper.dataset.part = part;
  stepper.append(less, create("output"), more);
  updateStepper(stepper);
  return stepper;
}

/** Copies in the deck and the Collection together. */
export const copiesNeeded = (name: string) =>
  (state.picks.get(name) ?? 0) + (state.collection.get(name) ?? 0);

function updateStepper(stepper: HTMLElement) {
  const name = stepper.dataset.pick!;
  const copies = state[stepper.dataset.part as Part].get(name) ?? 0;
  const { owned } = cardOf(name);
  const tooMany = copies > 0 && owned != null && copiesNeeded(name) > owned;
  stepper.dataset.n = String(copies);
  stepper.querySelector("button")!.disabled = !copies;
  const output = stepper.querySelector("output")!;
  output.textContent = String(copies);
  output.classList.toggle("over", tooMany);
  output.title = tooMany ? `You own ${owned}` : "";
}

// Fit

export const fitScore = (name: string) => relatedCards.synergies.fit(name, deckIdeas).score;

/** Says what links a card to the deck, such as "Brings Ward for Bane of Aventis". */
export function createFitNote(card: Card) {
  const note = create("div", null, "fit");
  note.dataset.fit = card.name;
  updateFitNote(note);
  return note;
}

function updateFitNote(note: HTMLElement) {
  const { shared } = relatedCards.synergies.fit(note.dataset.fit!, deckIdeas);
  const links = shared.map(({ idea, from, to }) =>
    from.length
      ? { text: `Uses ${capitalise(idea)} from`, cards: from }
      : { text: `Brings ${capitalise(idea)} for`, cards: to },
  );
  note.hidden = !links.length;
  note.textContent = links
    .slice(0, 3)
    .map(({ text, cards }) => {
      const others = cards.length > 1 ? ` and ${cards.length - 1} more` : "";
      return `${text} ${cards[0]}${others}`;
    })
    .join(" · ");
  note.title = links.map(({ text, cards }) => `${text} ${cards.join(", ")}`).join("\n");
}
