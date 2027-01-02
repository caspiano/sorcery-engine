import type { Card } from "../data/types";
import { textOf } from "../deck/file-text";
import { readOwned } from "../deck/import";
import { cards, findCard, knowsOwned, ownedKey } from "./catalogue";
import { byId, plural } from "./dom";

/*
 * The cards somebody owns. They stay in this browser, and there is no account. Much of the page
 * depends on them, so after a change it loads again.
 */

const dialog = byId<HTMLDialogElement>("owned");
const box = byId<HTMLTextAreaElement>("ownedText");
const note = byId("ownedNote");

export function setUpOwned() {
  const copies = cards.reduce((total, { owned }) => total + (owned ?? 0), 0);
  const open = byId("ownedOpen");
  open.textContent = knowsOwned ? `You own ${plural(copies, "card")}` : "Add the cards you own";
  open.onclick = () => dialog.showModal();
  byId("ownedForget").hidden = !knowsOwned;
  byId("ownedForget").onclick = () => {
    localStorage.removeItem(ownedKey);
    location.reload();
  };
  byId("ownedClose").onclick = () => dialog.close();
  byId("ownedSave").onclick = () => save([box.value]);

  const picker = byId<HTMLInputElement>("ownedPicker");
  byId("ownedFile").onclick = () => picker.click();
  picker.onchange = async () => {
    const files = [...picker.files!];
    // Choosing the same file again should read it again.
    picker.value = "";
    if (files.length) saveFiles(files);
  };
}

/** An app can export each folder to a file of its own, so several files add up. */
async function saveFiles(files: File[]) {
  try {
    const texts = await Promise.all(files.map(textOf));
    save(texts);
  } catch (problem) {
    note.textContent = (problem as Error).message;
  }
}

function save(texts: string[]) {
  try {
    const owned = new Map<Card, number>();
    const unknown: string[] = [];
    for (const text of texts) {
      const found = readOwned(text, findCard);
      for (const [card, count] of found.owned) owned.set(card, (owned.get(card) ?? 0) + count);
      unknown.push(...found.unknown);
    }
    if (!owned.size) throw new Error("There are no cards in this.");
    store(owned);
    if (!unknown.length) return location.reload();
    // The rest is saved. Names without a card stay in view until the box closes.
    box.value = unknown.join("\n");
    note.textContent = `Saved, except ${plural(unknown.length, "line")} without a known card:`;
    byId("ownedSave").hidden = true;
    dialog.onclose = () => location.reload();
  } catch (problem) {
    note.textContent = (problem as Error).message;
  }
}

function store(owned: Map<Card, number>) {
  const counts = Object.fromEntries([...owned].map(([{ name }, count]) => [name, count]));
  try {
    localStorage.setItem(ownedKey, JSON.stringify(counts));
  } catch {
    throw new Error("This browser does not let the page save anything.");
  }
}
