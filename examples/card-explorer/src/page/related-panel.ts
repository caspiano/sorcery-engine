import { fold } from "../data/names";
import type { Card } from "../data/types";
import type { RelatedCard } from "../related/types";
import { quote } from "../search/syntax";
import { closeCard } from "./card-dialog";
import { createFace } from "./card-view";
import {
  cardOf,
  hasCard,
  hasCollection,
  offeredRelations,
  related,
  relatedCards,
  rowOf,
} from "./catalogue";
import { button, countButton, create, setPressed } from "./dom";
import { answerHelp, noPartnersText, relationHelp, relationTabs } from "./relation-text";
import { setQuery, state } from "./state";

/* The related cards in the card dialog. What somebody chose here stays chosen for the next card. */

const elementOrder = ["Air", "Earth", "Fire", "Water"];

const chosen = {
  relation: offeredRelations[0],
  /** One way to answer a card, such as "remove", or "" for all. */
  way: "",
  element: "",
  ownedOnly: false,
};

type Found = [name: string, card: RelatedCard];
type Repaint = (focus: string) => void;

export function createRelatedPanel(card: Card, openRelated: (name: string) => void) {
  const panel = create("section");
  panel.id = "related";
  const repaint: Repaint = (focus) => {
    panel.replaceChildren(...createContent(card, repaint, openRelated));
    if (focus) panel.querySelector<HTMLElement>(focus)!.focus();
  };
  repaint("");
  return panel;
}

const isShown = (name: string) => !chosen.ownedOnly || !!cardOf(name).owned;

function createContent(card: Card, repaint: Repaint, openRelated: (name: string) => void) {
  const ways = createWayTabs(card, repaint);
  const wayWord = chosen.way && waysToAnswer[chosen.way as keyof typeof waysToAnswer].word;
  const wanted = wayWord ? `${wayWord} ${card.name}` : card.name;
  const all = [...findRelated(wanted).cards].filter(([name]) => hasCard(name));
  const shown = all.filter(([name]) => isShown(name)).sort(([, a], [, b]) => b.score - a.score);

  const mix = elementMix(card);
  const elements = createElementTabs(card, shown, mix, repaint);
  const inElement = chosen.element ? shown.filter(hasElement(chosen.element)) : shown;
  const fromOtherElement = !!mix && !!chosen.element && !card.elements.includes(chosen.element);
  if (fromOtherElement) inElement.sort(([, a], [, b]) => b.rate! - a.rate!);

  const tabs = createRelationTabs(repaint);
  if (shown.length) {
    const query = [
      `${chosen.relation}:${quote(wanted)}`,
      chosen.element && `element:${chosen.element}`,
      chosen.ownedOnly && "owned>0",
    ];
    tabs.append(
      button(`Show all ${inElement.length} in results`, () => {
        closeCard();
        setQuery(query.filter(Boolean).join(" "));
      }),
    );
  }
  return [
    tabs,
    create("small", introduction(card, fromOtherElement, shown.length > 0)),
    ...(ways.childElementCount ? [ways] : []),
    ...(elements.childElementCount ? [elements] : []),
    shown.length
      ? createStrip(inElement.slice(0, 10), openRelated)
      : create("p", nothingFoundText(card, all.length)),
  ];
}

const waysToAnswer = relatedCards.counterWays;

const findRelated = (wanted: string) =>
  relatedCards.find(chosen.relation, fold(wanted), [...state.picks.keys()]);

function introduction(card: Card, fromOtherElement: boolean, hasResults: boolean): string {
  let text = relationHelp[chosen.relation];
  if (fromOtherElement) {
    text = `${chosen.element} cards that lists with ${card.name} play most.`;
  } else if (chosen.relation === "counters") text = answerHelp(card.name);
  const players = related.with?.[related.names.indexOf(card.name)]?.[0];
  return chosen.relation === "with" && hasResults && players
    ? `${text} Based on ${players.toLocaleString()} players who listed ${card.name}.`
    : text;
}

function nothingFoundText(card: Card, hidden: number): string {
  if (hidden) return `You own none of the ${hidden} matches`;
  if (chosen.relation === "with") return noPartnersText(card.name) || "No matches";
  if (chosen.relation === "counters") return "No card is known to answer it";
  return chosen.relation === "purpose" ? "No other card comes close" : "No matches";
}

function createRelationTabs(repaint: Repaint) {
  const tabs = create("div", null, "actions tabs relations");
  for (const { field, label } of relationTabs) {
    const tab = button(label, () => {
      chosen.relation = field;
      repaint("[aria-pressed=true]");
    });
    setPressed(tab, field === chosen.relation);
    tabs.append(tab);
  }
  if (hasCollection) {
    const check = create("input");
    check.type = "checkbox";
    check.checked = chosen.ownedOnly;
    check.onchange = () => {
      chosen.ownedOnly = check.checked;
      repaint("input");
    };
    const label = create("label");
    label.append(check, "Only cards I own");
    tabs.append(label);
  }
  return tabs;
}

/** A card can answer another in several ways. Each way is a button, and so is all of them together. */
function createWayTabs(card: Card, repaint: Repaint) {
  const tabs = create("div", null, "actions tabs ways");
  const about = chosen.relation === "counters" ? findRelated(card.name).about : undefined;
  const answers = [...(about?.waysByCard ?? [])].filter(([name]) => isShown(name));
  const offered = Object.entries(waysToAnswer)
    .map(([way, { label }]) => ({
      way,
      label,
      count: answers.filter(([, ways]) => ways.some((one) => one.label === label)).length,
    }))
    .filter(({ count }) => count);
  if (!offered.some(({ way }) => way === chosen.way)) chosen.way = "";
  if (offered.length < 2) return tabs;

  for (const { way, label, count } of [
    { way: "", label: "All", count: answers.length },
    ...offered,
  ]) {
    const tab = countButton(label, count, () => {
      chosen.way = way;
      repaint(".ways [aria-pressed=true]");
    });
    setPressed(tab, way === chosen.way);
    tabs.append(tab);
  }
  return tabs;
}

const hasElement =
  (element: string) =>
  ([name]: Found) =>
    (rowOf(name).fields.element as string[]).includes(element);

/** The share of lists that play each element beside the card, then the share that play only its own. */
const elementMix = (card: Card) =>
  chosen.relation === "with" ? related.mix?.[related.names.indexOf(card.name)] : undefined;

/** Partners show the share of lists that play each element. The rest show how many cards have it. */
function createElementTabs(
  card: Card,
  shown: Found[],
  mix: number[] | undefined,
  repaint: Repaint,
) {
  const tabs = create("div", null, "actions tabs elements");
  const possible = mix ? elementOrder : [...elementOrder, "None"];
  const offered =
    chosen.relation === "with" && !mix
      ? []
      : possible.filter((element) => shown.some(hasElement(element)));
  if (!offered.includes(chosen.element)) chosen.element = "";
  if (offered.length < (mix ? 1 : 2)) return tabs;

  if (mix) {
    const alone = `${mix[4]}% of lists play only ${card.elements[0]}. Lists that play:`;
    tabs.append(create("small", card.elements.length === 1 ? alone : "Lists that play:"));
  }
  for (const element of ["", ...offered]) {
    const name = element === "None" ? "No element" : element;
    const share = mix
      ? `${mix[elementOrder.indexOf(element)]}%`
      : shown.filter(hasElement(element)).length;
    const tab = button(element ? `${name} ${share}` : "All", () => {
      chosen.element = element;
      repaint(".elements [aria-pressed=true]");
    });
    setPressed(tab, element === chosen.element);
    tabs.append(tab);
  }
  return tabs;
}

function createStrip(found: Found[], openRelated: (name: string) => void) {
  const strip = create("div", null, "strip");
  for (const [name, { rate, usual, reason }] of found) {
    const card = cardOf(name);
    const owned = card.owned == null ? "" : ` · ${card.owned} owned`;
    const text =
      chosen.relation === "with" ? `${rate}% of lists, ${usual}% without${owned}` : reason;
    const open = button("", () => openRelated(name));
    open.className = "open";
    if (card.type === "Site") open.classList.add("site");
    open.append(createFace(card), create("span", name), create("small", text));
    strip.append(open);
  }
  return strip;
}
