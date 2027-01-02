import { costCurve } from "../search/decklist";
import { create } from "./dom";

/** Height in pixels of the longest bar. */
const tallest = 44;

/** Draws the mana curve of the deck, with a bar for each cost. */
export function renderCurve(target: HTMLElement, cards: { cost: number | null; count: number }[]) {
  const { bars, withoutCost } = costCurve(cards);
  const most = Math.max(1, ...bars.map((bar) => bar.count));
  target.replaceChildren(
    ...bars.map(({ cost, count }) => {
      const bar = create("i");
      bar.style.setProperty("--h", `${count ? Math.max(2, (tallest * count) / most) : 0}px`);
      const column = create("div");
      column.append(create("span", count || ""), bar, create("span", cost));
      return column;
    }),
  );
  if (bars.length) {
    const rest = withoutCost ? ` · ${withoutCost} without a cost` : "";
    target.append(create("small", "mana cost · copies" + rest));
  }
  const counts = bars.map(({ cost, count }) => `${count} at ${cost}`).join(", ");
  target.setAttribute("aria-label", `Mana curve of the deck · ${counts}`);
}
