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

/** The query of the last render, to tell a new search from a new view of the same one. */
let renderedQuery: string | undefined;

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

  // New results start at the top, also for a reader who was further down the old ones.
  const results = document.querySelector("section")!;
  if (query !== renderedQuery && results.getBoundingClientRect().top < 0) results.scrollIntoView();
  renderedQuery = query;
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

/** On a phone the filters and the deck open and close. A wider page has columns for them. */
function setUpPanels() {
  const main = document.querySelector("main")!;
  const buttons = [...byId("panels").querySelectorAll("button")];
  /** How far down the results were when something else opened. */
  let leftAt = 0;
  const show = (panel: string) => {
    main.dataset.panel = panel;
    for (const button of buttons) setPressed(button, button.dataset.panel === panel);
  };
  for (const button of buttons) {
    const panel = button.dataset.panel!;
    button.onclick = () => {
      const closes = main.dataset.panel === panel;
      if (main.dataset.panel === "results") leftAt = scrollY;
      show(closes ? "results" : panel);
      // Closing goes back to the card somebody was at.
      scrollTo(0, closes ? leftAt : 0);
    };
  }
  // A search asked for from the deck brings its results into view.
  onSearch(() => {
    if (main.dataset.panel === "deck") show("results");
  });
  // The deck at a glance opens the deck.
  byId("panels").querySelector<HTMLElement>(".deck-strip")!.onclick = () => buttons.at(-1)!.click();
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
window.addEventListener("hashchange", restoreFromAddress);
restoreFromAddress();
