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
