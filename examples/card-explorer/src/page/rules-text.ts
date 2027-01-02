import { create } from "./dom";

/* Card text as it is printed, with symbols where the catalogue has (F) for an element or (2) for mana. */

const symbol = /\(([AEFW])\)|\((\d+|X)\)|([①②③])/g;
const elementNames: Record<string, string> = { A: "Air", E: "Earth", F: "Fire", W: "Water" };

/** Something to show in place of a part of the text. */
export interface Insert {
  start: number;
  end: number;
  element: HTMLElement;
}

/** One paragraph for each line. `insertsIn` can add to the symbols, such as links. */
export const createRules = (text: string, insertsIn: (line: string) => Insert[] = () => []) =>
  text.split(/\n+/).map((line) => {
    const paragraph = create("p");
    let end = 0;
    const inserts = [...symbolsIn(line), ...insertsIn(line)].sort((a, b) => a.start - b.start);
    for (const insert of inserts) {
      paragraph.append(line.slice(end, insert.start), insert.element);
      end = insert.end;
    }
    paragraph.append(line.slice(end));
    return paragraph;
  });

const symbolsIn = (line: string): Insert[] =>
  [...line.matchAll(symbol)].map(({ 0: whole, 1: element, 2: amount, 3: circled, index }) => ({
    start: index,
    end: index + whole.length,
    element: element
      ? createElementSymbol(elementNames[element])
      : createMana(amount ?? digitOf(circled)),
  }));

const digitOf = (circled: string) => circled.normalize("NFKC");

/** Air and Fire point up, Earth and Water down. Air and Earth have a bar. */
export function createElementSymbol(name: string) {
  const mark = create("span", null, "element");
  mark.style.color = `var(--${name.toLowerCase()})`;
  const pointsUp = name === "Air" || name === "Fire";
  const triangle = pointsUp ? "M8 2.5 14.5 13.5H1.5Z" : "M8 13.5 1.5 2.5H14.5Z";
  const bar = { Air: "M3.5 9.5H12.5", Earth: "M3.5 6.5H12.5" }[name] ?? "";
  mark.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="${triangle}${bar}"/></svg>`;
  return label(mark, name);
}

export const createMana = (amount: string) =>
  label(create("span", amount, "mana"), `${amount} mana`);

function label(mark: HTMLElement, text: string) {
  mark.setAttribute("role", "img");
  mark.setAttribute("aria-label", text);
  mark.title = text;
  return mark;
}
