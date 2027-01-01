import { fieldNamed } from "../data/fields";
import { byId } from "./dom";
import { setSelect } from "./select-menu";
import { searchBox, state } from "./state";

/* The address keeps the query and the view, so any search can be shared or bookmarked. */

const valueOf = (id: string) => byId<HTMLSelectElement>(id).value;

/** An ordinary search is only its query. Anything else needs named parameters. */
export function saveAddress() {
  const sort = valueOf("sort");
  const group = valueOf("group");
  const isPlain = state.view === "cards" && !group && (sort === "name" || sort === "match");
  const params = new URLSearchParams({
    view: state.view === "abilities" ? "abilities" : "cards",
    group,
    sort,
    show: state.view === "images" ? "images" : "",
    q: searchBox.value,
  });
  const address = isPlain ? encodeURIComponent(searchBox.value) : params.toString();
  history.replaceState(null, "", "#" + address);
}

export function readAddress() {
  const address = location.hash.slice(1);
  const isPlain = !address.startsWith("view=");
  const params = new URLSearchParams(isPlain ? "" : address);
  if (params.get("view") === "abilities") state.view = "abilities";
  else state.view = params.get("show") === "images" ? "images" : "cards";
  restoreSelect("group", params.get("group"), "");
  // Older links sort by "defence".
  restoreSelect("sort", fieldNamed(params.get("sort") ?? ""), "name");
  searchBox.value = isPlain ? decode(address) : (params.get("q") ?? "");
}

function restoreSelect(id: string, value: string | null, fallback: string) {
  const options = [...byId<HTMLSelectElement>(id).options];
  const isOffered = options.some((option) => option.value === value);
  setSelect(id, isOffered ? value! : fallback);
}

function decode(address: string): string {
  try {
    return decodeURIComponent(address);
  } catch {
    return address;
  }
}
