/** The element with this id. Every id used here is in `index.html`. */
export const byId = <T extends HTMLElement = HTMLElement>(id: string) =>
  document.getElementById(id) as T;

type Content = string | number | null | undefined;

export function create<Tag extends keyof HTMLElementTagNameMap>(
  tag: Tag,
  text?: Content,
  className?: string,
): HTMLElementTagNameMap[Tag] {
  const element = document.createElement(tag);
  if (text != null) element.textContent = String(text);
  if (className) element.className = className;
  return element;
}

/** A sentence that shows the name of a card in the font of card names. */
export function createSentence(
  tag: "small" | "p",
  sentence: string,
  cardName: string,
): HTMLElement {
  const element = create(tag);
  sentence.split(cardName).forEach((text, index) => {
    if (index) element.append(create("span", cardName, "card-name"));
    element.append(text);
  });
  return element;
}

export function button(text: Content, onClick: () => void): HTMLButtonElement {
  const element = create("button", text);
  element.onclick = onClick;
  return element;
}

/** A button with a number behind its text. */
export function countButton(text: string, count: number, onClick: () => void): HTMLButtonElement {
  const element = button(text + " ", onClick);
  element.append(create("small", count));
  return element;
}

/** One of several buttons of which one is chosen. */
export function setPressed(element: HTMLElement, pressed: boolean) {
  element.setAttribute("aria-pressed", String(pressed));
}

export const plural = (count: number, one: string, many = one + "s") =>
  `${count.toLocaleString()} ${count === 1 ? one : many}`;

/** A heading that shows or hides what is below it. The content is made when it is first opened. */
export function createFold(
  heading: HTMLElement[],
  className: string,
  createContent: () => HTMLElement[],
  { isOpen = false } = {},
) {
  const content = create("div");
  const show = (isShown: boolean) => {
    if (isShown && !content.childElementCount) content.append(...createContent());
    content.hidden = !isShown;
    toggle.setAttribute("aria-expanded", String(isShown));
  };
  const toggle = button("", () => show(content.hidden));
  toggle.className = "fold";
  show(isOpen);
  toggle.append(...heading);
  const box = create("div", null, className);
  box.append(toggle, content);
  return box;
}

/** Safari has no idle callbacks. */
const whenIdle = window.requestIdleCallback ?? ((callback: () => void) => setTimeout(callback, 16));
const pending = new WeakMap<HTMLElement, unknown[]>();

/** Shows the first items at once and adds the rest while the browser has nothing else to do. */
export function fill<T>(
  target: HTMLElement,
  items: T[],
  createItem: (item: T) => HTMLElement,
  first = 30,
) {
  pending.set(target, items);
  const add = (from: number, count: number) => {
    // A new search can come before the last one is complete.
    if (pending.get(target) !== items) return;
    target.append(...items.slice(from, from + count).map(createItem));
    const next = from + count;
    if (next < items.length) whenIdle(() => add(next, first));
  };
  add(0, first);
}
