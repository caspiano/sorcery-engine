import { capitalise } from "../data/names";
import type { Card } from "../data/types";
import type { Synergy } from "../related/synergies";
import { cardOf, hasCard, relatedCards } from "./catalogue";
import { button, create } from "./dom";
import { state } from "./state";

/* The cards of the deck, and what the results show about them. Kept in this browser only. */

const storageKey = "card-explorer-deck";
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
    state.picks = readStorage();
    announce("");
  };
  window.addEventListener("storage", ({ key }) => {
    if (key === storageKey) restore();
  });
  restore();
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

export function setPicks(picks: Map<string, number>, note = "") {
  state.picks = picks;
  try {
    localStorage.setItem(storageKey, JSON.stringify(Object.fromEntries(picks)));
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
export function createStepper(card: Card) {
  const add = (copies: number) => () => {
    const picks = new Map(state.picks);
    const total = (picks.get(card.name) ?? 0) + copies;
    if (total > 0) picks.set(card.name, total);
    else picks.delete(card.name);
    setPicks(picks);
  };
  const less = button("−", add(-1));
  less.setAttribute("aria-label", `Remove ${card.name} from the deck`);
  const more = button("+", add(1));
  more.setAttribute("aria-label", `Add ${card.name} to the deck`);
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
