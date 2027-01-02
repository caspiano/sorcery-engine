import { textOf } from "../deck/file-text";
import { deckAddress, readDeck } from "../deck/import";
import type { Card } from "../data/types";
import { findCard } from "./catalogue";
import { byId } from "./dom";
import type { Copies, DeckCards } from "../deck/zones";
import { state } from "./state";

/* Brings in a deck from a link, a file or pasted text. */

const box = byId<HTMLTextAreaElement>("importText");
const note = byId("deckNote");
const actions = [byId("importReplace"), byId("importAdd")] as HTMLButtonElement[];

type ChangeDeck = (cards: DeckCards, note: string) => void;

export function setUpImport(change: ChangeDeck) {
  const [replace, add] = actions;
  replace.onclick = () => importDeck(change, { keepsCards: false });
  add.onclick = () => importDeck(change, { keepsCards: true });
  byId("deckImport").onclick = () => showImport(byId("import").hidden);

  const picker = byId<HTMLInputElement>("importPicker");
  byId("importFile").onclick = () => picker.click();
  picker.onchange = () => {
    readFile(picker.files?.[0]);
    // Choosing the same file again should read it again.
    picker.value = "";
  };

  const panel = byId("deck");
  panel.ondragover = (event) => {
    if (event.dataTransfer?.types.includes("Files")) event.preventDefault();
  };
  panel.ondrop = (event) => {
    const file = event.dataTransfer?.files[0];
    if (!file) return;
    event.preventDefault();
    readFile(file);
  };
}

/** Opens or closes the box. Text to copy by hand is shown selected. */
export function showImport(show: boolean, { focus = true, text = "" } = {}) {
  byId("import").hidden = !show;
  byId("deckImport").setAttribute("aria-expanded", String(show));
  const [replace, add] = actions;
  const hasCards = state.picks.size + state.collection.size > 0;
  replace.textContent = hasCards ? "Replace deck" : "Import";
  add.hidden = !hasCards;
  // An empty deck always shows the box, and needs no button for it.
  byId("deckImport").hidden = !hasCards;
  if (text) box.value = text;
  if (show && focus) box.focus();
  if (text) box.select();
}

/** Shows the file in the box first, so nothing in the deck changes without a look at it. */
async function readFile(file: File | undefined) {
  if (!file) return;
  try {
    box.value = await textOf(file);
    note.textContent = file.name;
  } catch (problem) {
    note.textContent = (problem as Error).message;
  }
  showImport(true);
}

async function importDeck(change: ChangeDeck, { keepsCards }: { keepsCards: boolean }) {
  for (const button of actions) button.disabled = true;
  try {
    const found = readDeck(await readSource(), findCard);
    const { name, unknown, skipped } = found;
    // A link takes a moment, and the deck can change meanwhile.
    const cards: DeckCards = {
      picks: new Map(keepsCards ? state.picks : []),
      collection: new Map(keepsCards ? state.collection : []),
    };
    let added = 0;
    const addTo = (pile: Copies, found: Map<Card, number>) => {
      for (const [card, count] of found) {
        pile.set(card.name, (pile.get(card.name) ?? 0) + count);
        added += count;
      }
    };
    addTo(cards.picks, found.picks);
    addTo(cards.collection, found.collection);
    const missing = unknown.length && `Not found: ${unknown.join(", ")}`;
    if (!added) throw new Error(missing || "There are no cards in this.");
    const outside = skipped && `${skipped} tokens or maybe cards left out`;
    // Lines without a card stay in the box, to be corrected.
    box.value = unknown.join("\n");
    change(cards, [name, `${added} added`, outside, missing].filter(Boolean).join(" · "));
    showImport(unknown.length > 0);
  } catch (problem) {
    note.textContent = (problem as Error).message;
  } finally {
    for (const button of actions) button.disabled = false;
  }
}

/** What is in the box, or the deck it links to. */
async function readSource(): Promise<string> {
  const address = deckAddress(box.value);
  if (!address) return box.value;
  note.textContent = "Loading the deck…";
  let response: Response;
  try {
    response = await fetch(address, { signal: AbortSignal.timeout(10_000) });
  } catch {
    throw new Error("sorcerytcg.com did not answer. Try again, or paste the list.");
  }
  if (!response.ok) throw new Error("That deck is not there, or it is not public.");
  return response.text();
}
