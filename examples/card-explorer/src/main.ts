import { readAddress, saveAddress } from "./page/address";
import { setUpAutocomplete } from "./page/autocomplete";
import { isCardOpen, setUpCardDialog } from "./page/card-dialog";
import { cards, meta } from "./page/catalogue";
import { byId, setPressed } from "./page/dom";
import { fillFieldMenus } from "./page/field-names";
import {
  chooseSidebarField,
  renderChips,
  renderQuickFilters,
  renderSidebar,
  setUpFilters,
  updateFieldMenus,
} from "./page/filters";
import { fillAxisMenus, renderProfile, setUpProfile } from "./page/profile";
import { readRanking, renderRanking } from "./page/ranking";
import { renderError, renderResults, setUpResults, sortRows } from "./page/results";
import { setUpSelectMenus } from "./page/select-menu";
import { setUpDeck } from "./page/deck";
import { setUpOwned } from "./page/owned";
import {
  onRender,
  onSearch,
  readQuery,
  rowsMatching,
  searchBox,
  setQuery,
  showsAbilities,
  state,
  type View,
} from "./page/state";

/** What the last render showed, to tell other results from the same ones. */
let lastShown: string | undefined;
const groupMenu = byId<HTMLSelectElement>("group");

/** Searches, and shows everything that depends on the query. */
function render() {
  const query = searchBox.value;
  byId("manaNote").hidden = !allManaReads.test(query);
  for (const button of viewButtons) setPressed(button, button.dataset.view === state.view);
  readRanking(query);
  renderChips();

  let error: unknown;
  try {
    state.matches = rowsMatching(query);
    sortRows(state.matches);
    saveAddress();
  } catch (problem) {
    error = problem;
    state.matches = [];
  }
  renderError(error);
  byId("survey").hidden = !!error;
  renderResults(!!error);
  // The rest counts cards with parts of the query, so it waits until the query makes sense.
  if (!error) {
    updateFieldMenus();
    renderProfile();
    renderSidebar();
    renderQuickFilters();
  } else state.ranking = null;
  renderRanking();

  // Other results start at the top. The same ones, after a change to the deck, stay where they are.
  const shown = [query, state.view, byId<HTMLSelectElement>("sort").value, groupMenu.value].join(
    "\n",
  );
  if (shown !== lastShown) scrollToResults();
  lastShown = shown;
}

function scrollToResults() {
  const results = byId("results");
  if (results.getBoundingClientRect().top < 0) results.scrollIntoView();
  // On a phone the list and the line of controls scroll by themselves.
  byId("list").scrollTop = 0;
  byId("controls").scrollLeft = 0;
}

const viewButtons = [...byId("mode").children] as HTMLButtonElement[];

/** Shows another kind of row. The sidebar starts over, because the rows have other fields. */
function startView() {
  searchBox.placeholder = showsAbilities()
    ? "Search effects, abilities or card names…"
    : "Search names, rules or keywords…";
  byId<HTMLInputElement>("valueSearch").value = "";
  render();
  chooseSidebarField();
  renderSidebar();
}

function changeView(view: View) {
  const hadAbilities = showsAbilities();
  state.view = view;
  if (hadAbilities === showsAbilities()) render();
  else startView();
}

function restoreFromAddress() {
  readAddress();
  readQuery();
  startView();
}

/** A filter on all mana reads includes casting costs, which is rarely what somebody wants. */
const allManaReads = /\breads[:=]"?mana\b"?/i;

function setUpSearch() {
  searchBox.oninput = () => {
    readQuery();
    render();
  };
  byId("reset").onclick = () => {
    setQuery("");
    searchBox.focus();
  };
  byId("sort").onchange = render;
  byId("group").onchange = render;
  for (const button of viewButtons) {
    button.onclick = () => changeView(button.dataset.view as View);
  }
  const readOnly = (term: string) => () => setQuery(searchBox.value.replace(allManaReads, term));
  byId("payOnly").onclick = readOnly("payment:Mana");
  byId("otherOnly").onclick = readOnly("otherread:Mana");

  window.addEventListener("keydown", (event) => {
    const hasModifier = event.metaKey || event.ctrlKey || event.altKey;
    const isTyping = (event.target as Element).closest?.("input, textarea, select");
    if (event.key !== "/" || hasModifier || isCardOpen() || isTyping) return;
    event.preventDefault();
    searchBox.focus();
    searchBox.select();
  });
}

/** A phone shows one of these at a time, and each stays where somebody left it. */
function setUpPanels() {
  const main = document.querySelector("main")!;
  const buttons = [...byId("panels").querySelectorAll("button")];
  const scrollers: Record<string, string> = {
    results: "list",
    filters: "filters",
    deck: "deckView",
  };
  const show = (panel: string) => {
    main.dataset.panel = panel;
    for (const button of buttons) setPressed(button, button.dataset.panel === panel);
  };
  for (const button of buttons) {
    const panel = button.dataset.panel!;
    button.onclick = () => {
      if (main.dataset.panel === panel)
        byId(scrollers[panel]).scrollTo({ top: 0, behavior: "smooth" });
      else show(panel);
    };
  }
  // A search asked for from the deck brings its results into view.
  onSearch(() => {
    if (main.dataset.panel === "deck") show("results");
  });
  show("results");
}

function showTotals() {
  const abilities = cards.flatMap((card) => card.abilities).filter(({ key }) => key !== "-");
  byId("total").textContent = [
    `${cards.length.toLocaleString()} cards`,
    `${abilities.length.toLocaleString()} abilities`,
    `engine ${meta.engine}`,
  ].join(" · ");
}

onRender(render);
showTotals();
fillFieldMenus();
fillAxisMenus();
setUpSelectMenus();
setUpProfile();
setUpPanels();
setUpSearch();
setUpFilters();
setUpResults();
setUpCardDialog();
setUpAutocomplete();
setUpDeck();
setUpOwned();
window.addEventListener("hashchange", restoreFromAddress);
restoreFromAddress();
