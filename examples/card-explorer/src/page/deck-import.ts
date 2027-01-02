import { deckAddress, readDeck } from "../search/deck-formats";
import { findCard } from "./catalogue";
import { byId } from "./dom";
import { state } from "./state";

/* Brings in a deck from a link, a file or pasted text. */

const box = byId<HTMLTextAreaElement>("importText");
const note = byId("deckNote");
const actions = [byId("importReplace"), byId("importAdd")] as HTMLButtonElement[];

type ChangeDeck = (picks: Map<string, number>, note: string) => void;

export function setUpImport(change: ChangeDeck) {
  const [replace, add] = actions;
  replace.onclick = () => importDeck(new Map(), change);
  add.onclick = () => importDeck(new Map(state.picks), change);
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
  replace.textContent = state.picks.size ? "Replace deck" : "Import";
  add.hidden = !state.picks.size;
  if (text) box.value = text;
  if (show && focus) box.focus();
  if (text) box.select();
}

/** Shows the file in the box first, so nothing in the deck changes without a look at it. */
async function readFile(file: File | undefined) {
  if (!file) return;
  box.value = await file.text();
  showImport(true);
  note.textContent = file.name;
}

async function importDeck(picks: Map<string, number>, change: ChangeDeck) {
  for (const button of actions) button.disabled = true;
  try {
    const { name, copies, unknown, skipped } = readDeck(await readSource(), findCard);
    let added = 0;
    for (const [card, count] of copies) {
      picks.set(card.name, (picks.get(card.name) ?? 0) + count);
      added += count;
    }
    const missing = unknown.length && `Not found: ${unknown.join(", ")}`;
    if (!added) throw new Error(missing || "There are no cards in this.");
    const outside = skipped && `${skipped} Collection or Maybe cards left out`;
    // Lines without a card stay in the box, to be corrected.
    box.value = unknown.join("\n");
    change(picks, [name, `${added} added`, outside, missing].filter(Boolean).join(" · "));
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
