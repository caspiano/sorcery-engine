import { type Completion, createSuggester } from "../search/suggest";
import { offeredRelations, related, relatedCards } from "./catalogue";
import { byId, create } from "./dom";
import { rowNoun, searchBox, searchOptions, visibleRows } from "./state";

const menu = byId("suggestions");

let suggest: ReturnType<typeof createSuggester>;
let completion: Completion = { start: 0, end: 0, items: [] };
let active = -1;

/** Forgets the counts, which depend on the shortlist. */
export function resetSuggestions() {
  suggest = createSuggester({
    ...searchOptions,
    cardNames: related.names,
    ideas: relatedCards.ideasIn,
    relations: offeredRelations,
  });
}

/** Offers fields and values under the search box while somebody types. */
export function setUpAutocomplete() {
  resetSuggestions();
  // Clicking the scrollbar or the key hints must not close the menu.
  menu.parentElement!.onmousedown = (event) => event.preventDefault();
  searchBox.addEventListener("focus", open);
  searchBox.addEventListener("click", open);
  searchBox.addEventListener("blur", close);
  searchBox.addEventListener("input", (event) => {
    if (!(event as InputEvent).isComposing) open();
  });
  searchBox.addEventListener("keyup", ({ key }) => {
    if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(key)) open();
  });
  searchBox.addEventListener("keydown", onKey);
}

function open() {
  close();
  const { value, selectionStart, selectionEnd } = searchBox;
  if (selectionStart !== selectionEnd) return;
  completion = suggest(visibleRows(), value, selectionStart!, rowNoun());
  if (!completion.items.length) return;
  menu.replaceChildren(
    ...completion.items.map((item, index) => {
      const option = create("div");
      option.id = `suggestion-${index}`;
      option.setAttribute("role", "option");
      option.setAttribute("aria-selected", "false");
      option.append(create("span", item.label), create("small", item.detail));
      option.onclick = () => accept(index);
      return option;
    }),
  );
  menu.hidden = false;
  menu.scrollTop = 0;
  searchBox.setAttribute("aria-expanded", "true");
}

function close() {
  menu.hidden = true;
  searchBox.setAttribute("aria-expanded", "false");
  searchBox.removeAttribute("aria-activedescendant");
  active = -1;
}

function highlight(index: number) {
  menu.children[active]?.setAttribute("aria-selected", "false");
  active = index;
  const option = menu.children[index];
  option.setAttribute("aria-selected", "true");
  searchBox.setAttribute("aria-activedescendant", option.id);
  option.scrollIntoView({ block: "nearest" });
}

function accept(index: number) {
  const { start, end, items } = completion;
  const { insert, isField } = items[index];
  const needsSpace = !isField && !/^[\s)\]}|]/.test(searchBox.value.slice(end));
  searchBox.setRangeText(insert + (needsSpace ? " " : ""), start, end, "end");
  searchBox.focus({ preventScroll: true });
  searchBox.dispatchEvent(new Event("input", { bubbles: true }));
  if (!isField) close();
}

function onKey(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    if (menu.hidden) open();
    if (menu.hidden) return;
    const last = completion.items.length - 1;
    if (event.key === "ArrowDown") highlight(active === last ? 0 : active + 1);
    else highlight(active < 1 ? last : active - 1);
  } else if (menu.hidden) {
    return;
  } else if (event.key === "Escape") {
    close();
  } else if (event.key === "Enter") {
    if (active >= 0) accept(active);
    else close();
  } else if (event.key === "Tab" && !event.shiftKey && (active >= 0 || hasHalfTypedTerm())) {
    accept(Math.max(active, 0));
  } else {
    return;
  }
  event.preventDefault();
}

/** Otherwise Tab moves on to the next control as usual. */
function hasHalfTypedTerm(): boolean {
  const caret = searchBox.selectionStart!;
  return completion.start < caret || /[:=<>]$/.test(searchBox.value.slice(0, caret));
}
