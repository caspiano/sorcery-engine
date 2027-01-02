import { relationFields } from "../data/fields";
import { fold } from "../data/names";
import { findRelation } from "../search/query-text";
import { quote } from "../search/syntax";
import { cardOf, related, relatedCards } from "./catalogue";
import { button, byId, countButton, create, setPressed } from "./dom";
import { answerHelp, noPartnersText, relationHelp, relationTabs } from "./relation-text";
import { setSelect } from "./select-menu";
import { type Ranking, rowsMatching, searchBox, setQuery, state } from "./state";

/* A related-card term in the query ranks the results, and this panel explains them. */

const panel = byId("ranking");
const sortMenu = byId<HTMLSelectElement>("sort");
/** The ranked order that was last used, kept while the query is half typed. */
let rankedSort = "match";

/** Reads the related-card term out of the query, and offers the sort orders that go with it. */
export function readRanking(query: string) {
  const wasRanked = !!state.ranking;
  const sort = sortMenu.value;
  const isRankedSort = sort === "match" || sort === "together";
  const ranking = (state.ranking = rankingFor(query));

  // Player counts exist for one named card, not for a whole deck or the other relations.
  const hasPlayers = ranking?.field === "with" && !isDeck(ranking);
  for (const option of sortMenu.options) {
    if (option.value === "match") option.hidden = !ranking;
    if (option.value === "together") option.hidden = !hasPlayers;
  }
  if (wasRanked && isRankedSort) rankedSort = sort;
  const sortIsGone = sort === "together" && !hasPlayers;
  const isNew = !wasRanked && sort === "name";
  if (ranking && (sortIsGone || isNew)) setSelect("sort", hasPlayers ? rankedSort : "match");
  if (!ranking && isRankedSort) setSelect("sort", "name");
}

function rankingFor(query: string): Ranking | null {
  const term = findRelation(query, relationFields);
  if (!term) return null;
  try {
    const value = fold(term.value);
    const found = relatedCards.find(term.field, value, [...state.picks.keys()]);
    return { ...term, ...found, name: relatedCards.nameOf(value) };
  } catch {
    // The search itself reports what is wrong with the term.
    return null;
  }
}

const isDeck = ({ field, value }: Ranking) =>
  (field === "with" || field === "counters") && /^(deck|picked)$/.test(fold(value));

/** Puts another term in place of the one that ranks the results. */
const replaceTerm = ({ text }: Ranking, field: string, value: string) =>
  setQuery(searchBox.value.replace(text, () => `${field}:${quote(value)}`));

export function renderRanking() {
  const { ranking } = state;
  panel.hidden = !ranking;
  if (!ranking) return;
  panel.replaceChildren(
    ...(ranking.field === "interacts" ? createIdeaPanel(ranking) : createCardPanel(ranking)),
  );
}

function createIdeaPanel(ranking: Ranking): HTMLElement[] {
  const ways = countWays(ranking);
  const hasSideEffects = ways.some(({ level }) => level === 0);
  const help =
    "Cards that act on it come first, then cards that depend on it, mention it or have it." +
    (hasSideEffects ? " Side effects are listed only when you choose them." : "");
  return [
    create("b", `How cards interact with ${ranking.about!.name}`),
    createWayButtons(ranking, ways, (label) => label),
    create("small", help),
  ];
}

function createCardPanel(ranking: Ranking): HTMLElement[] {
  const forDeck = isDeck(ranking);
  const tabs = create("div", null, "actions");
  tabs.append(
    create(
      "b",
      forDeck
        ? ranking.field === "with"
          ? "Played with your deck"
          : "Counters to your deck"
        : ranking.name,
    ),
  );
  if (!forDeck) {
    for (const { field, label } of relationTabs) {
      const tab = button(label, () => replaceTerm(ranking, field, ranking.name ?? ranking.value));
      setPressed(tab, field === ranking.field);
      tabs.append(tab);
    }
  }

  const content: HTMLElement[] = [tabs];
  if (ranking.field === "counters" && ranking.about) {
    const words = new Map(
      Object.values(relatedCards.counterWays).map(({ label, word }) => [label, word]),
    );
    const question = (label: string) => `${words.get(label)} ${ranking.name}`;
    content.push(createWayButtons(ranking, countWays(ranking), question));
  }
  content.push(create("small", sourceText(ranking, forDeck)));
  const warning = ranking.field === "with" && !forDeck && noPartnersText(ranking.name!);
  if (warning) content.push(create("p", warning));
  return content;
}

interface CountedWay {
  label: string;
  level: number;
  count: number;
}

/** Counts the ways cards touch an idea or answer a card. The other filters in the query apply. */
function countWays({ text, about }: Ranking): CountedWay[] {
  const ways = new Map<string, CountedWay>();
  for (const { card } of rowsMatching(searchBox.value.replace(text, () => " "))) {
    for (const { label, level } of about!.waysByCard.get(card.name) ?? []) {
      if (!ways.has(label)) ways.set(label, { label, level, count: 0 });
      const way = ways.get(label)!;
      way.count++;
      way.level = level;
    }
  }
  return [...ways.values()].sort((a, b) => b.level - a.level || b.count - a.count);
}

/** One button for each way. The one that is on goes back to all of them. */
function createWayButtons(
  ranking: Ranking,
  ways: CountedWay[],
  questionFor: (label: string) => string,
) {
  const { name, way } = ranking.about!;
  const buttons = create("div", null, "actions ways");
  for (const { label, count } of ways) {
    const isOn = fold(label) === way;
    const element = countButton(label, count, () => {
      replaceTerm(ranking, ranking.field, isOn ? name : questionFor(label));
      panel.querySelector<HTMLElement>(".ways [aria-pressed=true]")?.focus();
    });
    setPressed(element, isOn);
    buttons.append(element);
  }
  return buttons;
}

/** Says what the results are based on. */
function sourceText(ranking: Ranking, forDeck: boolean): string {
  const { field } = ranking;
  if (field === "counters") return counterSource(ranking, forDeck);
  if (field === "purpose") return relationHelp.purpose;
  if (field === "similar") return `${relationHelp.similar} From the deck builder’s index.`;
  const lists = `${related.lists!.toLocaleString()} legal public Constructed lists by ${related.players!.toLocaleString()} players, to ${related.until}.`;
  return forDeck
    ? `Cards most often played with the cards of your deck in ${lists}`
    : `${relationHelp.with} From ${lists}`;
}

function counterSource({ name }: Ranking, forDeck: boolean): string {
  if (forDeck) {
    return "Cards that answer the most of your deck, from test games against each of its cards.";
  }
  if (!name || cardOf(name).type !== "Avatar" || !related.matchups) return answerHelp(name ?? "");
  const { rows, games, until } = related.matchups;
  const hasRivals = !!rows[name]?.length;
  const record = hasRivals
    ? "Avatars that beat it clearly more often than their overall strength predicts come first"
    : "No avatar beats it clearly more often than overall strength predicts";
  return (
    `${record}, from ${games.toLocaleString()} recorded games to ${until}. ` +
    `${hasRivals ? "Then the" : "These are"} cards that answer the most of what its decks usually ` +
    "play, from test games against each of them."
  );
}
