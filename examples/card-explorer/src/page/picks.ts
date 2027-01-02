import type { Card, Row } from "../data/types";
import type { DeckIdeas } from "../related/synergies";
import { whyNotAdd } from "../deck/rules";
import { type Copies, type DeckCards, type Pile, type Zone, zonesOf } from "../deck/zones";
import { abilityRows, cardOf, cardRows, hasCard, relatedCards, rowOf } from "./catalogue";
import { button, create } from "./dom";
import { showsAbilities, state } from "./state";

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

/** The − and + buttons beside a card. Without a pile they follow `state.addsTo`. */
export function createStepper(card: Card, pile?: Pile) {
  const pileNow = () => pile ?? state.addsTo;
  const change = (copies: number) => () => {
    const cards = new Map(state[pileNow()]);
    const total = (cards.get(card.name) ?? 0) + copies;
    const replaced = copies > 0 && pileNow() === "picks" ? avatarToReplace(card) : undefined;
    if (replaced) cards.delete(replaced);
    if (total > 0) cards.set(card.name, total);
    else cards.delete(card.name);
    holdStill(stepper, () =>
      setPicks({ [pileNow()]: cards }, replaced && `${card.name} replaces ${replaced}`),
    );
  };
  const stepper = create("span", null, "step");
  // A token is never in a deck.
  stepper.hidden = card.token;
  stepper.dataset.pick = card.name;
  if (pile) stepper.dataset.pile = pile;
  stepper.append(button("−", change(-1)), create("output"), button("+", change(1)));
  updateStepper(stepper);
  return stepper;
}

/** Changes the deck without moving the card in the results from under the pointer. */
function holdStill(stepper: HTMLElement, change: () => void) {
  const list = stepper.closest<HTMLElement>("#list");
  if (!list) return change();
  const name = stepper.dataset.pick!;
  const top = stepper.getBoundingClientRect().top;
  const pressed = [...stepper.children].indexOf(document.activeElement!);
  const index = state.matches.findIndex(({ card }) => card.name === name);
  // An effect has a place of its own, whichever cards have it.
  if (index >= 0 && !showsAbilities()) state.pinned = { row: state.matches[index], index };
  change();
  state.pinned = null;

  const now = stepper.isConnected
    ? stepper
    : list.querySelector<HTMLElement>(`[data-pick="${CSS.escape(name)}"]`);
  if (!now) return;
  // On a phone the list scrolls, and else the page does.
  const scroller = getComputedStyle(list).overflowY === "auto" ? list : document.scrollingElement!;
  scroller.scrollTop += now.getBoundingClientRect().top - top;
  if (now !== stepper) (now.children[pressed] as HTMLElement)?.focus({ preventScroll: true });
}

/** A deck has one Avatar, so adding another takes the place of the first. */
function avatarToReplace({ name, type }: Card) {
  if (type !== "Avatar") return undefined;
  return [...state.picks.keys()].find((other) => other !== name && cardOf(other).type === "Avatar");
}

/** Chooses where + in the results puts a card. */
export function addTo(pile: Pile) {
  state.addsTo = pile;
  announce("");
}

/** Copies in the deck and the Collection together. */
const copiesNeeded = (name: string) =>
  (state.picks.get(name) ?? 0) + (state.collection.get(name) ?? 0);

function updateStepper(stepper: HTMLElement) {
  const name = stepper.dataset.pick!;
  const pile = (stepper.dataset.pile as Pile | undefined) ?? state.addsTo;
  const where = pile === "picks" ? "deck" : "Collection";
  const card = cardOf(name);
  const copies = state[pile].get(name) ?? 0;
  const limit =
    pile === "picks" && avatarToReplace(card) ? undefined : whyNotAdd(card, pile, state, cardOf);
  stepper.dataset.n = String(copies);

  const [less, more] = stepper.querySelectorAll("button");
  less.disabled = !copies;
  less.setAttribute("aria-label", `Remove ${name} from the ${where}`);
  more.disabled = !!limit;
  more.title = limit ?? "";
  more.setAttribute("aria-label", `Add ${name} to the ${where}`);

  const { owned } = card;
  const tooMany = copies > 0 && owned != null && copiesNeeded(name) > owned;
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
