import { costCurve } from "../search/decklist";
import { button, create, setPressed } from "./dom";
import { state } from "./state";

/** Height in pixels of the longest bar. */
const tallest = 44;

/** Draws a bar for each mana cost. With `onPick`, each bar is a button. */
export function renderCurve(
  target: HTMLElement,
  cards: { cost: number | null; count: number }[],
  onPick?: (cost: number) => void,
) {
  const { bars, withoutCost } = costCurve(cards);
  const most = Math.max(1, ...bars.map((bar) => bar.count));
  target.replaceChildren(
    ...bars.map(({ cost, count }) => {
      const height = count ? Math.max(2, (tallest * count) / most) : 0;
      const bar = create("i");
      bar.style.setProperty("--h", `${height}px`);
      const column = onPick ? createCostButton(cost, count, onPick) : create("div");
      column.append(create("span", count || ""), bar, create("span", cost));
      return column;
    }),
  );
  if (bars.length) {
    const unit = onPick ? "mana cost" : "mana cost · copies";
    target.append(create("small", unit + (withoutCost ? ` · ${withoutCost} without a cost` : "")));
  }
  const counts = bars.map(({ cost, count }) => `${count} at ${cost}`).join(", ");
  target.setAttribute(
    "aria-label",
    onPick ? "Filter by mana cost" : `Mana curve of the deck · ${counts}`,
  );
}

function createCostButton(cost: number, count: number, onPick: (cost: number) => void) {
  const current = state.filters.selections.get("cost")?.values.get(String(cost));
  const element = button("", () => onPick(cost));
  setPressed(element, current === "included");
  element.setAttribute("aria-label", `${cost} mana · ${count} cards`);
  element.disabled = !count && !current;
  return element;
}
