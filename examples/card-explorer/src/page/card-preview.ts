import type { Card } from "../data/types";
import { openCard } from "./card-dialog";
import { createFace } from "./card-view";
import { rowOf } from "./catalogue";
import { byId, create } from "./dom";

/*
 * Shows a card while the pointer is on something that stands for it in the deck. A finger covers
 * several marks of the strip at once, so it can slide along them, and the card stays afterwards.
 */

const gap = 12;
const box = create("div");
box.id = "preview";
box.hidden = true;
box.setAttribute("aria-hidden", "true");
/** What the box belongs to. */
let shown: HTMLElement | null = null;

export function setPreview(element: HTMLElement, { name }: Card, copies: number | null) {
  element.dataset.preview = name;
  if (copies) element.dataset.copies = String(copies);
}

export function setUpPreview() {
  document.body.append(box);
  document.addEventListener("pointerover", ({ target, pointerType, clientX, clientY }) => {
    if (pointerType !== "mouse") return;
    const element = previewAt(target as Element, clientX, clientY);
    if (!element) box.hidden = true;
    else if (box.hidden || element !== shown) show(element);
  });
  const hide = ({ target }: Event) => {
    if (!box.contains(target as Node)) box.hidden = true;
  };
  document.addEventListener("pointerdown", hide, true);
  document.addEventListener("scroll", hide, true);
  document.documentElement.addEventListener("pointerleave", ({ pointerType }) => {
    if (pointerType === "mouse") box.hidden = true;
  });
  box.onclick = () => {
    box.hidden = true;
    openCard(rowOf(box.dataset.card!));
  };
  for (const strip of document.querySelectorAll<HTMLElement>(".deck-strip")) setUpStrip(strip);
}

/** What a mouse points at. The marks of the strip are thin, so the lines between them count too. */
function previewAt(target: Element, x: number, y: number): HTMLElement | null {
  const element = target.closest<HTMLElement>("[data-preview]");
  const isBetweenMarks = !element && target.matches(".deck-strip > span");
  if (isBetweenMarks) return nearestMark(target as HTMLElement, x, y);
  // Without room beside the deck, the picture would cover the list that somebody reads.
  const isInList = element?.matches(".pick") && !target.closest(".thumb");
  return isInList && !hasRoomBeside(rowOf(element!.dataset.preview!).card) ? null : element;
}

/** A finger on the strip shows the nearest card, also while it slides. A mouse click opens it. */
function setUpStrip(strip: HTMLElement) {
  /** A finger moves a little in a tap as well. */
  const slack = 6;
  let startX: number | null = null;
  let isTouch = false;
  let current: HTMLElement | null = null;
  const showNearest = ({ clientX, clientY }: MouseEvent) => {
    const next = nearestMark(strip, clientX, clientY);
    if (!next || next === current) return;
    current?.classList.remove("current");
    next.classList.add("current");
    current = next;
    show(next);
  };
  const stop = () => {
    startX = null;
    current?.classList.remove("current");
    current = null;
  };

  strip.addEventListener("pointerdown", ({ pointerType, clientX }) => {
    isTouch = pointerType !== "mouse";
    startX = isTouch ? clientX : null;
  });
  strip.addEventListener("pointermove", (event) => {
    if (startX == null || (!current && Math.abs(event.clientX - startX) < slack)) return;
    strip.setPointerCapture(event.pointerId);
    showNearest(event);
  });
  strip.addEventListener("pointerup", (event) => {
    if (isTouch) showNearest(event);
    stop();
  });
  strip.addEventListener("pointercancel", stop);
  strip.addEventListener("click", ({ target }) => {
    const { preview } = (target as HTMLElement).dataset;
    if (preview && !isTouch) openCard(rowOf(preview));
  });
}

function nearestMark(strip: HTMLElement, x: number, y: number) {
  let nearest: HTMLElement | null = null;
  let least = Infinity;
  for (const mark of strip.querySelectorAll<HTMLElement>("[data-preview]")) {
    const { left, right, top, bottom } = mark.getBoundingClientRect();
    // The strip can have two rows, and the row under the finger comes first.
    const distance = Math.abs(x - (left + right) / 2) + 1000 * Math.max(0, top - y, y - bottom);
    if (distance < least) [nearest, least] = [mark, distance];
  }
  return nearest;
}

const widthOf = (card: Card) => (card.type === "Site" ? 280 : 200);
const deckLeft = () => byId("deck").getBoundingClientRect().left;
const hasRoomBeside = (card: Card) => deckLeft() > widthOf(card) + 2 * gap;

/** Beside the deck if there is room, else above or below the element. */
function show(element: HTMLElement) {
  const { preview, copies } = element.dataset;
  const { card } = rowOf(preview!);
  const at = element.getBoundingClientRect();
  const width = widthOf(card);
  const fitsBeside = hasRoomBeside(card);
  shown = element;
  const face = createFace(card);
  box.replaceChildren(face);
  if (Number(copies) > 1) box.append(create("b", `×${copies}`));
  box.style.width = `${width}px`;
  box.dataset.card = preview;
  box.hidden = false;

  const place = () => {
    if (!face.isConnected || box.hidden) return;
    box.style.visibility = "";
    placeBox(at, fitsBeside ? deckLeft() - width - gap : at.left, fitsBeside);
  };
  const picture = face.querySelector("img");
  if (!picture || picture.complete) return place();
  // The image says how tall the card is, so the box waits for it.
  box.style.visibility = "hidden";
  picture.loading = "eager";
  picture.addEventListener("load", place);
  picture.addEventListener("error", place);
}

function placeBox(at: DOMRect, left: number, fitsBeside: boolean) {
  const { offsetWidth: width, offsetHeight: height } = box;
  const within = (value: number, size: number, limit: number) =>
    Math.max(gap, Math.min(value, limit - size - gap));
  const below = at.bottom + gap;
  const top = fitsBeside
    ? at.top + at.height / 2 - height / 2
    : below + height < innerHeight
      ? below
      : at.top - height - gap;
  box.style.left = `${within(left, width, innerWidth)}px`;
  box.style.top = `${within(top, height, innerHeight)}px`;
}
