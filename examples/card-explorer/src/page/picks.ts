import type { Card, Row } from "../data/types";
import type { DeckIdeas } from "../related/synergies";
import { type Copies, type DeckCards, type Pile, type Zone, zonesOf } from "../deck/zones";
import { abilityRows, cardOf, cardRows, hasCard, relatedCards, rowOf } from "./catalogue";
import { button, create } from "./dom";
import { state } from "./state";

/* The cards of the deck, and what the results show about them. Kept in this browser only. */

const storageKeys = { picks: "card-explorer-deck", collection: "card-explorer-collection" };
/** The ideas in the deck, for telling which other cards fit. */
let deckIdeas: DeckIdeas = { ideas: [] };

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

function readStorage(key: string): Copies {
  try {
    const stored: Record<string, unknown> = JSON.parse(localStorage.getItem(key) ?? "{}");
    return new Map(
      Object.entries(stored).filter(
        (entry): entry is [string, number] =>
          hasCard(entry[0]) &&
          !cardOf(entry[0]).token &&
          Number.isInteger(entry[1]) &&
          Number(entry[1]) > 0,
      ),
    );
  } catch {
    return new Map();
  }
}

/** Changes the piles that are given. */
export function setPicks(cards: Partial<DeckCards>, note = "") {
  Object.assign(state, cards);
  try {
    for (const pile of ["collection", "picks"] as const) {
      localStorage.setItem(storageKeys[pile], JSON.stringify(Object.fromEntries(state[pile])));
    }
  } catch {
    note = "This browser is not saving the deck";
  }
  announce(note);
}

function announce(note: string) {
  // The search tests these two like any other field.
  for (const { card, fields } of [...cardRows, ...abilityRows]) {
    fields.picked = state.picks.get(card.name) ?? 0;
    fields.in = fields.picked ? ["deck"] : [];
  }
  deckIdeas = relatedCards.synergies.gather(state.picks);
  change(note);
  for (const stepper of document.querySelectorAll<HTMLElement>("[data-pick]")) {
    updateStepper(stepper);
  }
  for (const fit of document.querySelectorAll<HTMLElement>("[data-fit]")) updateFitNote(fit);
}

// Cards

export interface PickedCard {
  row: Row;
  card: Card;
  count: number;
}

const cardsOf = (pile: Pile): PickedCard[] =>
  [...state[pile]].map(([name, count]) => ({ row: rowOf(name), card: cardOf(name), count }));

export const zonesInDeck = () => zonesOf(cardsOf("picks").map(({ card }) => card));
export const cardsIn = ({ pile, holds }: Zone) => cardsOf(pile).filter(({ card }) => holds(card));
export const countCopies = (cards: PickedCard[]) =>
  cards.reduce((total, { count }) => total + count, 0);

/** Copies that the deck and its Collection need beyond the ones somebody owns. */
export const copiesMissing = () =>
  [...new Set([...state.picks.keys(), ...state.collection.keys()])].reduce(
    (sum, name) => sum + Math.max(0, copiesNeeded(name) - (cardOf(name).owned ?? Infinity)),
    0,
  );

// Copies

/** The − and + buttons beside a card. A token is never in a deck. */
export function createStepper(card: Card, pile: Pile = "picks") {
  const add = (copies: number) => () => {
    const picks = new Map(state[pile]);
    const total = (picks.get(card.name) ?? 0) + copies;
    if (total > 0) picks.set(card.name, total);
    else picks.delete(card.name);
    setPicks({ [pile]: picks });
  };
  const where = pile === "picks" ? "deck" : "Collection";
  const less = button("−", add(-1));
  less.setAttribute("aria-label", `Remove ${card.name} from the ${where}`);
  const more = button("+", add(1));
  more.setAttribute("aria-label", `Add ${card.name} to the ${where}`);
  const stepper = create("span", null, "step");
  stepper.hidden = card.token;
  stepper.dataset.pick = card.name;
  stepper.dataset.pile = pile;
  stepper.append(less, create("output"), more);
  updateStepper(stepper);
  return stepper;
}

/** Copies in the deck and the Collection together. */
const copiesNeeded = (name: string) =>
  (state.picks.get(name) ?? 0) + (state.collection.get(name) ?? 0);

function updateStepper(stepper: HTMLElement) {
  const name = stepper.dataset.pick!;
  const copies = state[stepper.dataset.pile as Pile].get(name) ?? 0;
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
      ? { text: `Uses ${idea} from`, cards: from }
      : { text: `Brings ${idea} for`, cards: to },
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
