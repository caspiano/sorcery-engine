import type { Row } from "../data/types";
import { rowOf } from "./catalogue";
import { createCardHeading, createCardText, createPicture } from "./card-view";
import { byId, create } from "./dom";
import { createRelatedPanel } from "./related-panel";
import { onSearch, state } from "./state";

/* The card dialog. Previous and next walk through the current results. */

const dialog = byId<HTMLDialogElement>("zoom");
let shown: Row | undefined;
/** The cards that led here, through their text or their related cards. */
let trail: Row[] = [];

export function setUpCardDialog() {
  byId("zoomBack").onclick = () => openCard(trail.at(-1)!, trail.slice(0, -1));
  byId("zoomPrev").onclick = () => walk(-1);
  byId("zoomNext").onclick = () => walk(1);
  byId("zoomClose").onclick = closeCard;
  onSearch(closeCard);
  dialog.onclick = ({ target }) => {
    if (target === dialog) closeCard();
  };
  dialog.onkeydown = ({ target, key }) => {
    if ((target as Element).matches("input")) return;
    if (key === "ArrowLeft") walk(-1);
    if (key === "ArrowRight") walk(1);
  };
}

export const isCardOpen = () => dialog.open;
const closeCard = () => dialog.close();

export function openCard(row: Row, from: Row[] = []) {
  shown = row;
  trail = from;
  const { card } = row;
  const whole = rowOf(card.name);
  byId("zoomTitle").replaceChildren(...createCardHeading(whole));
  const text = create("div");
  text.append(...createCardText(whole, followTo), createRelatedPanel(card, followTo));
  const body = byId("zoomBody");
  body.classList.toggle("site", card.type === "Site");
  body.replaceChildren(card.art ? createPicture(card) : create("div", card.name, "face"), text);

  const back = byId("zoomBack");
  back.hidden = !trail.length;
  if (trail.length) back.textContent = `← ${trail.at(-1)!.card.name}`;
  const names = namesInResults();
  const position = names.indexOf(card.name);
  const last = names.length - 1;
  byId("zoomAt").textContent =
    position < 0 ? "" : `${(position + 1).toLocaleString()} of ${(last + 1).toLocaleString()}`;
  byId<HTMLButtonElement>("zoomPrev").disabled = position < 1;
  byId<HTMLButtonElement>("zoomNext").disabled = position < 0 || position >= last;
  if (!dialog.open) dialog.showModal();
  body.scrollTop = 0;
}

/** Opens a card that this one leads to, and leaves a way back. */
function followTo(name: string) {
  openCard(rowOf(name), [...trail, rowOf(shown!.card.name)]);
}

/** A card can have several effects in the results, but the dialog shows it once. */
const namesInResults = () => [...new Set(state.matches.map(({ card }) => card.name))];

function walk(step: number) {
  const names = namesInResults();
  const position = shown ? names.indexOf(shown.card.name) : -1;
  const next = position < 0 ? undefined : names[position + step];
  if (next) openCard(rowOf(next));
}
