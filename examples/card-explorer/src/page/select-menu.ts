import { byId, create } from "./dom";

/*
 * Replaces the browser's menu for a `select` element with a listbox that can be searched. The select
 * stays in the page and keeps the value, so the rest of the code can use it as usual.
 */

interface Control {
  select: HTMLSelectElement;
  trigger: HTMLButtonElement;
  label: HTMLSpanElement;
}

interface Choice {
  option: HTMLOptionElement;
  row: HTMLElement;
}

const controls = new Map<HTMLSelectElement, Control>();
const menu = create("div", null, "select-menu");
const search = create("input");
const list = create("div");

let current: Control | undefined;
let choices: Choice[] = [];
let active = -1;
/** What was typed on a menu without a search box, until a short pause. */
let typed = { text: "", at: 0 };

/** Gives every `select` in the page a searchable menu. */
export function setUpSelectMenus() {
  menu.hidden = true;
  menu.popover = "manual";
  search.type = "search";
  search.placeholder = "Find an option";
  search.autocomplete = "off";
  search.setAttribute("aria-label", "Find an option");
  search.setAttribute("role", "combobox");
  search.setAttribute("aria-autocomplete", "list");
  search.setAttribute("aria-controls", "select-options");
  list.id = "select-options";
  list.setAttribute("role", "listbox");
  list.tabIndex = -1;
  menu.append(search, list);
  document.body.append(menu);

  search.addEventListener("keydown", onMenuKey);
  list.addEventListener("keydown", onMenuKey);
  search.addEventListener("input", () => {
    showChoices();
    placeMenu();
    setActive(0);
  });
  // Keeps the focus where it is while an option is clicked.
  list.addEventListener("pointerdown", (event) => {
    if (event.pointerType === "mouse" && choiceAt(event) >= 0) event.preventDefault();
  });
  list.addEventListener("pointermove", (event) => {
    if (choiceAt(event) >= 0) setActive(choiceAt(event), false);
  });
  list.addEventListener("click", (event) => choose(choiceAt(event)));

  const isOutside = (target: EventTarget | null) =>
    !menu.contains(target as Node) && !current?.trigger.contains(target as Node);
  document.addEventListener(
    "pointerdown",
    (event) => {
      if (isOutside(event.target)) close();
    },
    true,
  );
  document.addEventListener("focusin", (event) => {
    if (isOutside(event.target)) close();
  });
  document.addEventListener(
    "scroll",
    ({ target }) => {
      if (current && target instanceof Node && target.contains(current.trigger)) close();
    },
    true,
  );
  window.addEventListener("resize", placeMenu);

  for (const select of document.querySelectorAll("select")) addTrigger(select);
}

/** Changes a select without a `change` event. */
export function setSelect(id: string, value: string) {
  const select = byId<HTMLSelectElement>(id);
  select.value = value;
  showValue(controls.get(select)!);
}

/** Hides the select and puts a button in its place. */
function addTrigger(select: HTMLSelectElement) {
  const trigger = create("button", null, "select-button");
  trigger.type = "button";
  trigger.id = `${select.id}-trigger`;
  trigger.setAttribute("role", "combobox");
  trigger.setAttribute("aria-expanded", "false");
  trigger.setAttribute("aria-controls", list.id);
  const caption = select.labels[0];
  const captionText = [...caption.childNodes]
    .filter((node) => node !== select)
    .map((node) => node.textContent)
    .join(" ")
    .trim();
  trigger.setAttribute("aria-label", select.getAttribute("aria-label") ?? captionText);
  caption.htmlFor = trigger.id;

  const label = create("span");
  label.id = `${trigger.id}-value`;
  trigger.setAttribute("aria-describedby", label.id);
  trigger.append(label);

  const wrapper = create("span", null, "select");
  select.hidden = true;
  select.before(wrapper);
  wrapper.append(select, trigger);

  const control = { select, trigger, label };
  controls.set(select, control);
  select.addEventListener("change", () => showValue(control));
  trigger.addEventListener("click", () => (current === control ? close(true) : open(control)));
  trigger.addEventListener("keydown", (event) => onTriggerKey(event, control));
  showValue(control);
}

function showValue({ select, label }: Control) {
  label.textContent = select.selectedOptions[0]?.label || "Choose an option";
}

function open(control: Control, step = 0) {
  close();
  current = control;
  typed.text = "";
  search.value = "";
  search.hidden = !("searchable" in control.select.dataset);
  search.setAttribute("aria-expanded", "true");
  list.setAttribute("aria-label", control.trigger.getAttribute("aria-label")!);
  showChoices();
  menu.hidden = false;
  control.trigger.setAttribute("aria-expanded", "true");
  menu.showPopover();
  placeMenu();

  const last = choices.length - 1;
  const selected = choices.findIndex(({ option }) => option.selected);
  const first = step < 0 ? last : 0;
  setActive(selected < 0 ? first : Math.max(0, Math.min(selected + step, last)));
  focusOwner().focus({ preventScroll: true });
}

function close(restoreFocus = false) {
  if (!current) return;
  const { trigger } = current;
  current = undefined;
  menu.hidePopover();
  menu.hidden = true;
  trigger.setAttribute("aria-expanded", "false");
  trigger.removeAttribute("aria-activedescendant");
  search.setAttribute("aria-expanded", "false");
  search.removeAttribute("aria-activedescendant");
  if (restoreFocus) trigger.focus({ preventScroll: true });
}

/** The element that keeps the keyboard focus while the menu is open. */
const focusOwner = () => (search.hidden ? current!.trigger : search);

function showChoices() {
  const query = search.value.trim().toLowerCase();
  const groups = new Map<Element, HTMLElement>();
  const content = document.createDocumentFragment();
  choices = [];
  active = -1;
  for (const option of current!.select.options) {
    if (option.hidden || !option.label.toLowerCase().includes(query)) continue;
    const row = optionRow(option);
    row.dataset.choice = String(choices.length);
    choices.push({ option, row });
    const parent = option.parentElement;
    if (!(parent instanceof HTMLOptGroupElement)) {
      content.append(row);
      continue;
    }
    if (!groups.has(parent)) {
      groups.set(parent, optionGroup(parent.label));
      content.append(groups.get(parent)!);
    }
    groups.get(parent)!.append(row);
  }
  if (!choices.length) {
    const empty = create("div", "No matching options", "select-empty");
    empty.setAttribute("role", "status");
    content.append(empty);
  }
  list.replaceChildren(content);
}

function optionGroup(label: string) {
  const group = create("div");
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", label);
  const title = create("div", label, "select-group");
  title.setAttribute("aria-hidden", "true");
  group.append(title);
  return group;
}

function optionRow(option: HTMLOptionElement) {
  const row = create("div", null, "select-option");
  row.id = `${list.id}-${option.index}`;
  row.setAttribute("role", "option");
  row.setAttribute("aria-selected", String(option.selected));
  const check = create("span", option.selected ? "✓" : "", "select-check");
  check.setAttribute("aria-hidden", "true");
  row.append(check, create("span", option.label));
  return row;
}

/** Puts the menu under its button, or above it where there is more room. */
function placeMenu() {
  if (!current) return;
  const margin = 8;
  const gap = 4;
  const anchor = current.trigger.getBoundingClientRect();
  const width = Math.min(Math.max(anchor.width, 176), innerWidth - margin * 2);
  const left = Math.min(Math.max(anchor.left, margin), innerWidth - width - margin);
  menu.style.width = `${width}px`;
  menu.style.left = `${left}px`;

  const below = innerHeight - anchor.bottom - gap - margin;
  const above = anchor.top - gap - margin;
  const tallest = Math.min(320, innerHeight * 0.6);
  const wanted = Math.min(list.scrollHeight + search.offsetHeight + 2, tallest);
  const goesAbove = below < wanted && above > below;
  menu.style.maxHeight = `${Math.max(0, Math.min(goesAbove ? above : below, tallest))}px`;
  const top = goesAbove ? anchor.top - gap - menu.offsetHeight : anchor.bottom + gap;
  menu.style.top = `${top}px`;
}

function setActive(index: number, scroll = true) {
  choices[active]?.row.removeAttribute("data-active");
  active = index;
  const row = choices[index]?.row;
  if (!row) return focusOwner().removeAttribute("aria-activedescendant");
  row.setAttribute("data-active", "");
  focusOwner().setAttribute("aria-activedescendant", row.id);
  if (scroll) row.scrollIntoView({ block: "nearest" });
}

function choiceAt(event: Event): number {
  const row = (event.target as Element).closest<HTMLElement>("[data-choice]");
  return row ? Number(row.dataset.choice) : -1;
}

function choose(index: number) {
  const option = choices[index]?.option;
  if (!option || !current) return;
  const { select } = current;
  close(true);
  if (option.selected) return;
  select.selectedIndex = option.index;
  select.dispatchEvent(new Event("change", { bubbles: true }));
}

const isPrintable = (event: KeyboardEvent) =>
  event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey;

function onTriggerKey(event: KeyboardEvent, control: Control) {
  if (current === control) return onMenuKey(event);
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    open(control, event.key === "ArrowDown" ? 1 : -1);
  } else if (event.key !== " " && isPrintable(event)) {
    open(control);
    if (search.hidden) return onMenuKey(event);
    event.preventDefault();
    search.value = event.key;
    search.dispatchEvent(new Event("input"));
  }
}

function onMenuKey(event: KeyboardEvent) {
  const last = choices.length - 1;
  switch (event.key) {
    case "ArrowDown":
      setActive(Math.min(active + 1, last));
      break;
    case "ArrowUp":
      setActive(Math.max(0, active - 1));
      break;
    case "Enter":
      choose(active);
      break;
    case "Escape":
      close(true);
      break;
    case "Tab":
      // The focus still moves on.
      return close(true);
    default:
      // In the search box every other key edits the text.
      if (!search.hidden || !onListKey(event)) return;
  }
  event.preventDefault();
  event.stopPropagation();
}

/** Keys for a menu without a search box. Returns whether the key did something. */
function onListKey(event: KeyboardEvent): boolean {
  if (event.key === " ") choose(active);
  else if (event.key === "Home") setActive(0);
  else if (event.key === "End") setActive(choices.length - 1);
  else if (isPrintable(event)) jumpTo(event.key);
  else return false;
  return true;
}

function jumpTo(key: string) {
  const now = Date.now();
  const text = (now - typed.at > 500 ? "" : typed.text) + key.toLowerCase();
  typed = { text, at: now };
  const index = choices.findIndex(({ option }) => option.label.toLowerCase().startsWith(text));
  if (index >= 0) setActive(index);
}
