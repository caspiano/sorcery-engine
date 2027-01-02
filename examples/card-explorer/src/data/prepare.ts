import { timingName } from "./fields";
import { affectedByRole, mechanicsOf, outcomeMechanic } from "./mechanics";
import { fold } from "./names";
import { symmetryOf } from "./symmetry";
import type { Ability, Card, Effect, EffectGroup, EngineTerm, Row, Term } from "./types";

/** Turns a card from the page data into a row the search can test. */
export function prepareCard(card: Card): Row {
  const abilities = prepareAbilities(card);
  const described = new Set(abilities.flatMap((ability) => ability.terms.flatMap((t) => t.does)));
  return { card, fields: cardFieldValues(card), abilities, seen: seenEffects(card, described) };
}

/** One row per ability, which takes the fields of its card. */
export function abilityRowsOf(row: Row): Row[] {
  return row.abilities
    .filter((ability) => ability.hook !== "-")
    .map((ability) => ({
      ...row,
      seen: [],
      abilities: [ability],
      fields: { ...row.fields, search: fold([row.card.name, ...ability.ability].join("\n")) },
    }));
}

function cardFieldValues(card: Card): Record<string, unknown> {
  const keywords = Object.keys(card.keywords);
  return {
    ...card,
    ...card.thresholds,
    word: card.text.match(/[\p{L}\p{N}]+/gu) ?? [],
    element: card.elements.length ? card.elements : ["None"],
    elements: card.elements.length,
    subtype: card.subtypes,
    keyword: keywords,
    set: card.sets,
    defense: card.defence,
    power: powerOf(card),
    in: [],
    picked: 0,
    search: fold([card.name, card.text, ...keywords].join("\n")),
  };
}

/** Where attack and defense differ, the rules take the average, rounded down. */
function powerOf({ attack, defence }: Card): number | null {
  return attack == null ? null : Math.floor((attack + (defence ?? attack)) / 2);
}

function prepareAbilities(card: Card): Ability[] {
  const abilities = card.abilities.map((ability) => ({
    ...ability,
    hook: timingName(ability.key.split("/")[0]),
  }));
  const cardActions = abilities.flatMap(({ hook, does }) =>
    does.map((action) => ({ ...action, hook })),
  );

  return abilities.map((ability) => {
    const terms = ability.terms.map((engineTerm, step): Term => {
      const term = unpackTerm(engineTerm);
      const actions = ability.does.filter((action) => action.step === step);
      const mechanics = actions.map((action) => mechanicsOf(action, term, card, ability));
      // Taking a card from the collection matters even when the effect is about the card it becomes.
      const fromCollection = term.op === "Transfer" && term.arg[0] === "Collection";
      return {
        ...term,
        does: distinct([...mechanics.flat(), fromCollection && "uses the collection"]),
        to: distinct([
          ...actions.flatMap((a) => [affectedByRole[a.role], a.targeted && "target"]),
          fromCollection && affectedByRole[term.role],
        ]),
        symmetry: distinct(
          actions.map((action, i) =>
            symmetryOf(action, term, ability, cardActions, mechanics[i].length > 0),
          ),
        ),
      };
    });
    const searchable = terms
      .filter((term) => !term.payment)
      .flatMap((term) => [term.effect, term.scope, ...term.condition]);
    return {
      ...ability,
      terms,
      ability: [ability.hook, ability.checkpoint, ability.binding, ...searchable],
    };
  });
}

/** `{Write: ["Location", "Replace"]}` becomes an operation, its arguments and what it reads or writes. */
function unpackTerm(term: EngineTerm): Omit<Term, keyof Effect> {
  const [op, values] = typeof term.op === "string" ? [term.op, []] : Object.entries(term.op)[0];
  const arg = [values].flat() as string[];
  const reads = op === "Read" ? arg[0] : null;
  const beforePayment = term.read_at === "BeforePayment";
  return {
    ...term,
    op,
    arg,
    effect: [op, ...arg].join("."),
    condition: term.conditions ?? [],
    reads,
    payment: beforePayment ? reads : null,
    otherread: beforePayment ? null : reads,
    writes: op === "Write" ? arg[0] : null,
    min: term.quantity?.min,
    max: term.quantity?.max,
  };
}

/** Losing your own cards like this is usually a cost. */
const costsToYou = new Set([
  "kill",
  "destroy",
  "banish",
  "steal",
  "lower power",
  "disable",
  "silence",
  "replace site",
  "remove site",
]);

/**
 * What test games saw a card do, for effects its description leaves out. Damage to an Avatar is not
 * listed as losing life, nor a spent Stealth as removing it, since those follow from the first effect.
 */
function seenEffects(card: Card, described: Set<string>): EffectGroup[] {
  const terms: Effect[] = [];
  for (const [what, side, kind] of card.seen) {
    const mechanic = outcomeMechanic(what, kind);
    const yours = side === "ally";
    if (!mechanic || described.has(mechanic) || kind === "Automaton") continue;
    if (yours && costsToYou.has(what)) continue;
    // Shooting is already the Ranged keyword.
    if (what === "damage" && "ranged" in card.keywords) continue;
    const isPlayer = kind === "Avatar" || kind === "Player";
    const affected = isPlayer ? (yours ? "you" : "opponent") : yours ? "allies" : "enemies";
    terms.push({ does: [mechanic], to: [affected], symmetry: [] });
  }
  return terms.length ? [{ terms }] : [];
}

const distinct = (values: (string | false | null | undefined)[]) => [
  ...new Set(values.filter((value): value is string => !!value)),
];
