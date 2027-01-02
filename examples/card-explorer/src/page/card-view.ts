import { fold } from "../data/names";
import { outcomeMechanic } from "../data/mechanics";
import type { Ability, Card, Row, Term } from "../data/types";
import { quote } from "../search/syntax";
import { describeAbility, describeSeen, hookName, type SearchLink } from "../wording";
import { meta, rowOf } from "./catalogue";
import { openCard } from "./card-dialog";
import { button, create, plural } from "./dom";
import { fieldHelp, fieldName, plainName, valueName } from "./field-names";
import { createFitNote, createStepper } from "./picks";
import { narrowBy, showsAbilities, state, valuesOf } from "./state";

/** Shows a row the way the current view does. */
export function createResult(row: Row): HTMLElement {
  if (showsAbilities()) return createAbilityRow(row);
  return state.view === "images" ? createTile(row.card) : createCardRow(row);
}

/** One line of the list. */
export function createCardRow(row: Row): HTMLElement {
  const { card } = row;
  const thumbnail = button("", () => openCard(row));
  thumbnail.className = "open thumb";
  // The name beside it does the same.
  thumbnail.tabIndex = -1;
  thumbnail.setAttribute("aria-hidden", "true");
  if (card.art) thumbnail.append(createPicture(card));

  const rules = create("div", null, "rules");
  rules.append(...(card.text || "—").split(/\n+/).map((line) => create("p", line)));
  const reason = state.ranking?.cards.get(card.name)?.reason;
  if (reason) rules.append(create("div", reason, "why"));
  rules.append(createFitNote(card));
  const { length } = row.abilities.filter(({ hook }) => hook !== "-");
  if (length && !showsAbilities()) {
    const more = button(`What it does · ${plural(length, "ability", "abilities")}`, () =>
      openCard(row),
    );
    more.className = "open more";
    rules.append(more);
  }

  const layout = create("div", null, "card");
  layout.append(thumbnail, createTitle(row), rules, createNumbers(row));
  const article = create("article");
  article.append(layout);
  return article;
}

function createTitle(row: Row) {
  const open = button(row.card.name, () => openCard(row));
  open.className = "open";
  const title = create("div", null, "name");
  title.append(open, createBadge(row.card), create("small", thresholdText(row.card)));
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

/** The heading of the card dialog: the name, and the facts that the list has in columns. */
export function createCardHeading({ card, fields }: Row): HTMLElement[] {
  const { cost, attack, defence, owned } = card;
  const power = defence === attack ? `${fields.power} power` : `${attack} / ${defence} power`;
  const facts = [
    cost != null && `${cost} mana`,
    thresholdText(card),
    attack != null && power,
    owned != null && `${owned} owned`,
  ];
  const name = create("h2", card.name);
  name.id = "zoomName";
  const line = create("div", null, "facts");
  line.append(createBadge(card), create("span", facts.filter(Boolean).join(" · ")));
  return [name, createStepper(card), line];
}

/** The rules and what the engine says about them, for the card dialog. */
export function createCardText(row: Row): HTMLElement[] {
  const rules = create("section", null, "rules");
  rules.append(...(row.card.text || "No rules text").split(/\n+/).map((line) => create("p", line)));
  const reason = state.ranking?.cards.get(row.card.name)?.reason;
  if (reason) rules.append(create("div", reason, "why"));
  rules.append(createFitNote(row.card));
  if (row.abilities[0].hook === "-" && !meta.boards) return [rules];
  return [rules, createAbilities(row)];
}

/** Two columns, so cost and power line up from card to card. */
function createNumbers({ card, fields }: Row) {
  const { cost, owned, attack, defence } = card;
  const numbers = create("div", null, "numbers");
  numbers.append(
    create("span", cost == null ? "" : `${cost} mana`),
    create("span", owned == null ? "" : `${owned} owned`, owned ? "" : "none"),
    create("span", attack == null ? "" : `${fields.power} power`),
    createStepper(card),
  );
  if (defence != null && defence !== attack) {
    const both = create("small", `${attack} / ${defence}`);
    both.title = `${attack} attack, ${defence} defense`;
    numbers.append(both);
  }
  return numbers;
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
  const tile = create("article", null, "tile");
  tile.append(open, line);
  const reason = state.ranking?.cards.get(card.name)?.reason;
  if (reason) tile.append(create("small", reason));
  tile.append(createFitNote(card));
  return tile;
}

// Ability view

function createAbilityRow(row: Row) {
  const [ability] = row.abilities;
  const { steps, events } = describeAbility(ability);
  const does = steps.length
    ? steps.flatMap((step) => step.links.map((link) => link.text))
    : events.map((event) => `Can cause ${event.text}`);
  const scopes = valuesOf(row, "scope").filter((scope) => scope !== "Unspecified");

  const summary = create("summary");
  summary.append(
    create("span", row.card.name),
    create("span", hookName(ability.hook)),
    create("span", [...new Set(does)].join(" · ") || plainName(ability.binding)),
    create("small", scopes.map(plainName).join(" · ") || "—"),
  );
  return createDetails(summary, "abilityRow", () => {
    const filters = create("div", null, "actions");
    for (const field of ["hook", "checkpoint", "binding"] as const) {
      const value = ability[field];
      if (value === "-") continue;
      filters.append(
        button(`${fieldName(field)} = ${valueName(field, value)}`, () =>
          narrowBy(`${field}=${JSON.stringify(value)}`),
        ),
      );
    }
    return [filters, createCardRow(row), createAbilityPanel(ability)];
  });
}

// What the engine says

function createAbilities({ card, abilities }: Row) {
  const section = create("section", null, "what");
  section.append(
    create("h3", "What it does"),
    ...abilities.filter(({ hook }) => hook !== "-").map(createAbilityPanel),
    ...(meta.boards ? [createSeenPanel(card)] : []),
  );
  return section;
}

/** A `details` element that makes its content when it is first opened. */
export function createDetails(
  summary: HTMLElement,
  className: string,
  createContent: () => HTMLElement[],
) {
  const details = create("details", null, className);
  details.append(summary);
  details.ontoggle = () => {
    if (details.open && details.childElementCount === 1) details.append(...createContent());
  };
  return details;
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
      note.prepend(searchButton(symmetry, fieldHelp("symmetry")), separator);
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
  const summary = create("summary", `Raw engine terms · ${ability.terms.length}`);
  return createDetails(summary, "raw", () => {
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

/** What happened when the engine played the card on random boards, beside the same boards without it. */
function createSeenPanel(card: Card) {
  const title = create("div", null, "line");
  title.append(create("b", "Seen in test games"), create("small", `${meta.boards} random boards`));
  const panel = create("div", null, "ability seen");
  panel.append(title);

  const outcomes = describeSeen(card.seen);
  for (const { what, kind, label, who, when } of outcomes) {
    const mechanic = outcomeMechanic(what, kind);
    const query = mechanic && `does:${quote(mechanic)}`;
    const line = create("div", null, "does");
    line.append(
      query
        ? searchButton({ text: label, query }, "Find other cards that do this")
        : create("span", label),
      create("span", who),
      create("small", when),
    );
    panel.append(line);
  }
  if (!outcomes.length) {
    const text = "Nothing changed. The card may need a set-up the random boards did not have.";
    panel.append(create("small", text));
  }
  return panel;
}
