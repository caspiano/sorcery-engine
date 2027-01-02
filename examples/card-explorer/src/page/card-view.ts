import { fold } from "../data/names";
import type { Ability, Card, Row, Term } from "../data/types";
import { describeAbility, type SearchLink } from "../wording";
import { mentionsIn, meta, rowOf } from "./catalogue";
import { openCard } from "./card-dialog";
import { button, create, createFold, plural } from "./dom";
import { plainName } from "./field-names";
import { fieldHelp } from "../search/field-help";
import { createFitNote, createStepper } from "./picks";
import { createRules } from "./rules-text";
import { narrowBy, state } from "./state";

/** Shows a card the way the current view does. */
export function createResult(row: Row): HTMLElement {
  return state.view === "images" ? createTile(row.card) : createCardRow(row);
}

/** One line of the list. */
export function createCardRow(row: Row): HTMLElement {
  const { card } = row;
  const rules = create("div", null, "rules");
  rules.append(...createRules(card.text || "—"));
  const reason = state.ranking?.cards.get(card.name)?.reason;
  if (reason) rules.append(create("div", reason, "why"));
  rules.append(createFitNote(card));
  const { length } = row.abilities.filter(({ hook }) => hook !== "-");
  if (length) {
    const more = button(`What it does · ${plural(length, "ability", "abilities")}`, () =>
      openCard(row),
    );
    more.className = "open more";
    rules.append(more);
  }

  const layout = create("div", null, "card");
  layout.append(createThumbnail(row), createTitle(row), rules, createCopies(card));
  const article = create("article");
  article.append(layout);
  // The name is the button for the keyboard. For a pointer, the whole row is.
  article.onclick = ({ target }) => {
    const isOnButton = (target as Element).closest("button, output");
    if (!isOnButton && getSelection()?.isCollapsed) openCard(row);
  };
  return article;
}

/** A piece of the art. The name beside it opens the card as well, so the keyboard skips this one. */
export function createThumbnail(row: Row) {
  const thumbnail = button("", () => openCard(row));
  thumbnail.className = "open thumb";
  thumbnail.tabIndex = -1;
  thumbnail.setAttribute("aria-hidden", "true");
  if (row.card.art) thumbnail.append(createPicture(row.card));
  return thumbnail;
}

function createTitle(row: Row) {
  const open = button(row.card.name, () => openCard(row));
  open.className = "open";
  const title = create("div", null, "name");
  title.append(open, createBadge(row.card), create("span", costText(row), "costs"));
  return title;
}

function createBadge({ type, rarity, subtypes }: Card) {
  const shown = subtypes.length > 4 ? [`${subtypes.length} subtypes`] : subtypes;
  const badge = create("span", [type, rarity, ...shown].join(" · "), "badge");
  badge.title = subtypes.join(" · ");
  return badge;
}

function thresholdText({ elements, thresholds }: Card) {
  const needs = elements.map((element) => {
    const needed = thresholds[fold(element)];
    return needed ? `${element}\u00a0${needed}` : element;
  });
  return needs.join(" / ") || "No element";
}

/** What it takes to play the card and the power it has: `3 mana · Air 3 · 4 power`. */
function costText({ card, fields }: Row): string {
  const { cost, attack, defence } = card;
  const power = defence === attack ? `${fields.power} power` : `${attack} / ${defence} power`;
  return [cost != null && `${cost} mana`, thresholdText(card), attack != null && power]
    .filter(Boolean)
    .join(" · ");
}

/** The heading of the card dialog: the name and the same facts as in the list. */
export function createCardHeading(row: Row): HTMLElement[] {
  const { card } = row;
  const facts = [costText(row), card.owned != null && `${card.owned} owned`];
  const name = create("h2", card.name);
  name.id = "zoomName";
  const line = create("div", null, "facts");
  line.append(createBadge(card), create("span", facts.filter(Boolean).join(" · ")));
  if (card.token) return [name, line];
  const collection = create("span", null, "beside");
  collection.append(create("small", "Collection"), createStepper(card, "collection"));
  const deck = create("span", null, "beside");
  deck.append(create("small", "Deck"), createStepper(card, "picks"));
  return [name, deck, collection, line];
}

/** The rules and what the engine says about them, for the card dialog. Cards in the rules are links. */
export function createCardText(row: Row, follow: (name: string) => void): HTMLElement[] {
  const rules = create("section", null, "rules");
  const linksIn = (line: string) =>
    mentionsIn(row.card, line).map(({ name, start, end }) => {
      const element = button(line.slice(start, end), () => follow(name));
      element.className = "open";
      return { start, end, element };
    });
  rules.append(...createRules(row.card.text || "No rules text", linksIn));
  const reason = state.ranking?.cards.get(row.card.name)?.reason;
  if (reason) rules.append(create("div", reason, "why"));
  rules.append(createFitNote(row.card));
  if (row.abilities[0].hook === "-") return [rules];
  return [rules, createAbilities(row)];
}

/** Two columns, so cost and power line up from card to card. */
function createCopies(card: Card) {
  const copies = create("div", null, "copies");
  const { owned } = card;
  if (owned != null) copies.append(create("span", `${owned} owned`, owned ? "" : "none"));
  copies.append(createStepper(card));
  return copies;
}

export function createPicture(card: Card, onMissing?: (picture: HTMLImageElement) => void) {
  const picture = create("img");
  picture.loading = "lazy";
  picture.decoding = "async";
  picture.alt = "";
  picture.src = meta.images.replace("{}", encodeURIComponent(card.art!));
  picture.onerror = () => (onMissing ? onMissing(picture) : picture.remove());
  return picture;
}

/** The whole card face, or its name if there is no image. */
export function createFace(card: Card) {
  const face = create("span", null, "face");
  face.append(
    card.art ? createPicture(card, (picture) => picture.replaceWith(card.name)) : card.name,
  );
  return face;
}

function createTile(card: Card) {
  const open = button("", () => openCard(rowOf(card.name)));
  open.className = "open";
  open.setAttribute("aria-label", card.name);
  open.append(createFace(card));
  let fact = card.type;
  if (card.owned != null) fact = `${card.owned} owned`;
  else if (card.cost != null) fact = `${card.cost} mana`;
  const line = create("div", null, "line");
  line.append(create("small", fact), createStepper(card));
  const tile = create("article", null, card.type === "Site" ? "tile site" : "tile");
  tile.append(open, line);
  const reason = state.ranking?.cards.get(card.name)?.reason;
  if (reason) tile.append(create("small", reason));
  tile.append(createFitNote(card));
  return tile;
}

// What the engine says

function createAbilities({ abilities }: Row) {
  const section = create("section", null, "what");
  section.append(
    create("h3", "What it does"),
    ...abilities.filter(({ hook }) => hook !== "-").map(createAbilityPanel),
  );
  return section;
}

function createAbilityPanel(ability: Ability) {
  const { when, tags, steps, triggers, checks, events } = describeAbility(ability);
  const panel = create("div", null, "ability");
  const title = create("div", null, "line");
  title.append(create("b", when), create("small", tags.join(" · ")));
  panel.append(title);

  for (const step of steps) {
    const names = create("span");
    for (const link of step.links) {
      names.append(searchButton(link, "Find other cards that do this"), " ");
    }
    const note = create("small", [step.timing, ...step.details].filter(Boolean).join(" · "));
    if (step.symmetry) {
      const symmetry = { text: step.symmetry, query: `symmetry:${step.symmetry}` };
      const separator = note.textContent ? " · " : "";
      note.prepend(searchButton(symmetry, fieldHelp.symmetry.text), separator);
    }
    const line = create("div", null, "does");
    line.append(names, create("span", [step.who, step.where].filter(Boolean).join(", ")), note);
    panel.append(line);
  }

  const asides: [string, SearchLink[]][] = [
    ["Triggers on", triggers],
    ["Checks", checks],
    ["Can cause", events],
  ];
  for (const [label, links] of asides) {
    if (!links.length) continue;
    const line = create("div", null, "aside");
    line.append(
      create("small", label),
      ...links.map((link) => searchButton(link, "Find other cards with this")),
    );
    panel.append(line);
  }

  if (!steps.length && asides.every(([, links]) => !links.length)) {
    const text = ability.hook === "-" ? "No abilities to describe" : "No separate steps recorded";
    panel.append(create("small", text));
  }
  panel.append(createRawTerms(ability));
  return panel;
}

function searchButton({ text, query }: SearchLink, title: string) {
  const element = button(text, () => narrowBy(query));
  element.title = title;
  return element;
}

/** The engine's own terms, for anyone who wants to check the wording above. */
function createRawTerms(ability: Ability) {
  const heading = [create("span", `Raw engine terms · ${ability.terms.length}`)];
  return createFold(heading, "raw", () => {
    const { checkpoint, binding, coverage, consumer } = ability;
    const head = create("div", null, "term");
    for (const title of ["Term", "Where", "Who", "Certainty and branch"]) {
      head.append(create("small", title));
    }
    return [
      create("small", [checkpoint, binding, coverage, consumer].join(" · ")),
      head,
      ...ability.terms.flatMap(createRawTerm),
    ];
  });
}

function createRawTerm(term: Term): HTMLElement[] {
  const line = create("div", null, "term");
  line.append(
    button(term.effect, () => narrowBy(`effect=${JSON.stringify(term.effect)}`)),
    create("span", term.scope === "Unspecified" ? "" : plainName(term.scope)),
    create("span", term.role),
    create("span", `${term.mode} · ${term.branch}`),
  );
  const more = [
    term.payment && "before payment",
    term.read_at !== "BeforePayment" && term.read_at,
    term.exact_at,
    term.layer,
    term.quantity && `amount ${term.min}–${term.max ?? "∞"}`,
    ...term.condition,
  ].filter(Boolean);
  return more.length ? [line, create("small", more.join(" · "))] : [line];
}
