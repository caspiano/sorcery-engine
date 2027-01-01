import type { Row } from "../data/types";
import { rowOf } from "./catalogue";
import { createCardRow, createPicture } from "./card-view";
import { byId, create } from "./dom";
import { createRelatedPanel } from "./related-panel";
import { narrowScreen, state } from "./state";

/* The card dialog. Previous and next walk through the current results. */

const dialog = byId<HTMLDialogElement>("zoom");
let shown: Row | undefined;
/** The cards that led here through their related cards. */
let trail: Row[] = [];

export function setUpCardDialog() {
  byId("zoomBack").onclick = () => openCard(trail.at(-1)!, trail.slice(0, -1));
  byId("zoomPrev").onclick = () => walk(-1);
  byId("zoomNext").onclick = () => walk(1);
  byId("zoomClose").onclick = closeCard;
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
export const closeCard = () => dialog.close();

export function openCard(row: Row, from: Row[] = []) {
  shown = row;
  trail = from;
  const { card } = row;
  const whole = rowOf(card.name);
  const details = createCardRow(whole);
  byId("zoomBody").replaceChildren(
    card.art ? createPicture(card) : create("div", card.name, "thumb"),
    details,
    createRelatedPanel(card, followTo),
  );
  if (!narrowScreen.matches && whole.abilities[0].hook !== "-") {
    details.querySelector<HTMLDetailsElement>(".evidence")!.open = true;
  }

  const back = byId("zoomBack");
  back.hidden = !trail.length;
  if (trail.length) back.textContent = `← ${trail.at(-1)!.card.name}`;
  const position = state.matches.indexOf(row);
  const last = state.matches.length - 1;
  byId("zoomAt").textContent = position < 0 ? "" : `${position + 1} of ${last + 1}`;
  byId<HTMLButtonElement>("zoomPrev").disabled = position < 1;
  byId<HTMLButtonElement>("zoomNext").disabled = position < 0 || position >= last;
  if (!dialog.open) dialog.showModal();
}

/** Opens a related card and leaves a way back. */
function followTo(name: string) {
  openCard(rowOf(name), [...trail, rowOf(shown!.card.name)]);
  dialog.scrollTop = 0;
}

function walk(step: number) {
  const position = shown ? state.matches.indexOf(shown) : -1;
  const next = position < 0 ? undefined : state.matches[position + step];
  if (next) openCard(next);
}
