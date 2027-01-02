import type { Card } from "../data/types";
import { openCard } from "./card-dialog";
import { createFace } from "./card-view";
import { rowOf } from "./catalogue";
import { byId, create } from "./dom";

/* Shows a card while the pointer is on something that stands for it in the deck. */

const gap = 12;
const box = create("div");
box.id = "preview";
box.hidden = true;
box.setAttribute("aria-hidden", "true");

export function setPreview(element: HTMLElement, { name }: Card, copies: number | null) {
  element.dataset.preview = name;
  if (copies) element.dataset.copies = String(copies);
}

export function setUpPreview() {
  document.body.append(box);
  document.addEventListener("pointerover", ({ target, pointerType }) => {
    const element = (target as Element).closest<HTMLElement>("[data-preview]");
    if (element && pointerType === "mouse") show(element);
    else box.hidden = true;
  });
  for (const event of ["pointerdown", "scroll", "pointerleave"]) {
    document.documentElement.addEventListener(event, () => (box.hidden = true), true);
  }
  // In the list the name opens the card. A mark does the same.
  byId("deck").querySelector<HTMLElement>(".deck-strip")!.onclick = ({ target }) => {
    const { preview } = (target as HTMLElement).dataset;
    if (preview) openCard(rowOf(preview));
  };
}

/** Beside the deck if there is room, else above or below the element. */
function show(element: HTMLElement) {
  const { preview, copies } = element.dataset;
  const { card } = rowOf(preview!);
  const at = element.getBoundingClientRect();
  const deckLeft = byId("deck").getBoundingClientRect().left;
  const width = card.type === "Site" ? 280 : 200;
  const fitsBeside = deckLeft > width + 2 * gap;
  // Without room beside it, the picture would cover the list that somebody reads.
  if (!fitsBeside && element.matches(".pick .open:not(.thumb)")) {
    box.hidden = true;
    return;
  }
  const caption = create("small", copies ? `${preview} · ${copies}` : preview);
  box.replaceChildren(createFace(card), caption);
  box.classList.toggle("site", card.type === "Site");
  box.style.width = `${width}px`;
  box.hidden = false;

  const height = box.offsetHeight;
  const within = (value: number, size: number, limit: number) =>
    Math.max(gap, Math.min(value, limit - size - gap));
  const below = at.bottom + gap;
  const top = fitsBeside
    ? at.top + at.height / 2 - height / 2
    : below + height < innerHeight
      ? below
      : at.top - height - gap;
  box.style.left = `${within(fitsBeside ? deckLeft - width - gap : at.left, width, innerWidth)}px`;
  box.style.top = `${within(top, height, innerHeight)}px`;
}
