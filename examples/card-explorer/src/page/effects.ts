import type { Row } from "../data/types";
import { type AbilityStep, describeAbility, hookName, type SearchLink } from "../wording";
import { openCard } from "./card-dialog";
import { button, create, plural } from "./dom";
import { plainName } from "./field-names";
import { createStepper } from "./picks";
import { narrowBy } from "./state";

/*
 * The effects view: an index of everything cards do. Each effect is a heading, with the cards that
 * have it beside it: when it happens, to whom, and under which conditions.
 */

interface Use {
  row: Row;
  /** Missing if the ability only causes events or has no steps. */
  step?: AbilityStep;
}

interface Effect {
  name: string;
  query: string;
  uses: Use[];
}

/** The most common effects first. An ability that does several things is under each of them. */
export function groupByEffect(rows: Row[]): Effect[] {
  const effects = new Map<string, Effect>();
  const add = ({ text, query }: SearchLink, use: Use) => {
    if (!effects.has(text)) effects.set(text, { name: text, query, uses: [] });
    const { uses } = effects.get(text)!;
    if (!uses.some(({ row, step }) => row === use.row && step === use.step)) uses.push(use);
  };
  for (const row of rows) {
    const [ability] = row.abilities;
    const { steps, events } = describeAbility(ability);
    for (const step of steps) for (const link of step.links) add(link, { row, step });
    if (steps.length) continue;
    for (const { text, query } of events) add({ text: `Can cause ${text}`, query }, { row });
    if (events.length) continue;
    const query = `binding=${JSON.stringify(ability.binding)}`;
    add({ text: plainName(ability.binding), query }, { row });
  }
  return [...effects.values()].sort(
    (a, b) => b.uses.length - a.uses.length || a.name.localeCompare(b.name),
  );
}

export function countEffects(rows: Row[]): string {
  const cards = new Set(rows.map((row) => row.card.name)).size;
  return `${plural(groupByEffect(rows).length, "effect")} on ${plural(cards, "card")}`;
}

export function createEffect({ name, query, uses }: Effect): HTMLElement {
  const open = button(name, () => narrowBy(query));
  open.className = "open";
  open.title = "Show only this effect";
  const heading = create("h3");
  heading.append(open, create("b", uses.length));
  const list = create("div");
  list.append(...uses.map(createUse));
  const section = create("section", null, "effect");
  section.append(heading, list);
  return section;
}

function createUse({ row, step }: Use) {
  const open = button(row.card.name, () => openCard(row));
  open.className = "open";
  const target = step ? [step.who, step.where].filter(Boolean).join(", ") : "";
  const conditions = step ? [step.symmetry, step.timing, ...step.details].filter(Boolean) : [];
  const what = create("span", target);
  if (conditions.length) {
    what.append(create("small", `${target ? " · " : ""}${conditions.join(" · ")}`));
  }
  const line = create("div", null, "use");
  line.append(open, create("span", hookName(row.abilities[0].hook)), what, createStepper(row.card));
  return line;
}
