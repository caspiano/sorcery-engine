import {
  abilityFields,
  cardFields,
  comparisons,
  effectFields,
  numericFields,
  olderFieldNames,
  partialFields,
  relationFields,
  termFields,
} from "../data/fields";
import { closestNames, fold } from "../data/names";
import type { Ability, EffectGroup, Row } from "../data/types";
import { type CompileOptions, compile, type Scope } from "./compile";
import { CURSOR, isPunctuation, quote } from "./syntax";

interface IndexedValue {
  value: string;
  key: string;
  count: number;
  /** Numbers of the rows that have it. */
  rows: number[];
}

/** Field to folded value to the rows that have it. */
type ValueIndex = Map<string, Map<string, IndexedValue>>;

export interface Suggestion {
  label: string;
  detail: string;
  insert: string;
  /** A field still needs a value, so the menu stays open. */
  isField?: boolean;
  count?: number;
}

export interface Completion {
  /** The part of the query that a suggestion replaces. */
  start: number;
  end: number;
  items: Suggestion[];
}

interface Candidate extends Suggestion {
  score: number;
  /** For a value that also finds others, such as `cost>=3`: the field and which values it finds. */
  finds?: { field: string; matches: (other: IndexedValue) => boolean };
}

export interface SuggesterOptions extends Omit<CompileOptions, "collect"> {
  /** Every card name, for the fields that take one. Leave out if there is no related data. */
  cardNames?: string[];
  /** Words for `interacts:` with the number of these rows that each finds. */
  ideas?: (rows: Row[]) => [string, number][];
  /** Relation fields that have data. */
  relations?: string[];
}

const fieldHelp: Record<string, string> = {
  interacts: "Anything that gives, breaks, needs or has it · interacts:ward",
  does: "What it does, in plain words · does:limits",
  to: "Who the effect applies to · does:draws to:opponent",
  symmetry: "Treats both players alike, or favors one · symmetry:symmetric",
  hits: "What it can remove or stop",
  removes: "What it can take out of the realm · removes:site",
  counters: 'What answers a card or avatar · counters:"stops Cherubim"',
  with: "Played with a card in public decks",
  similar: "Similar rules to a card",
  purpose: "Does the same job as a card",
  keyword: "Printed keyword",
  element: "Element · element:water element:fire for both",
  elements: "How many elements · elements>=2",
  scope: "Where the effect applies",
  type: "Card type",
  subtype: "Minion type or other subtype",
  cost: "Mana cost · cost<=3",
  power: "Power · power>=4 · power>cost",
  attack: "Attack power",
  defense: "Defense power",
  hook: "Ability timing",
  payment: "Checks before payment",
  otherread: "Reads outside BeforePayment",
  reads: "All checks including payment",
  writes: "Game state changed by an ability",
  name: "Card title",
  word: "Whole word in the rules",
  text: "Rules fragment or phrase",
  owned: "Copies in your collection",
  op: "Engine operation",
  effect: "Operation and arguments",
  read_at: "When a check happens",
  min: "Lower quantity bound",
  max: "Upper quantity bound",
};

/** Offered before anything is typed. */
const firstFields =
  "interacts does to symmetry removes hits counters hook keyword element elements type cost power subtype with similar scope reads writes name word owned effect".split(
    " ",
  );

/** Searched for a bare word, in the order they are offered. */
const bareWordFields =
  "interacts keyword hook does symmetry to element scope type subtype name word rarity set op reads writes effect".split(
    " ",
  );

/** Fields that take the name of a card. */
const cardNameFields = ["name", "with", "counters", "similar", "purpose"];

/**
 * Suggests fields and values for a half-typed query. Only values that some card still has after the
 * other filters are offered.
 */
export function createSuggester(options: SuggesterOptions = {}) {
  const { cardNames, relations = relationFields } = options;
  const cardNameIndex = cardNames && valuesWithCounts(cardNames.map((name) => [name, 0]));
  const fullIndexes = new WeakMap<Row[], ValueIndex>();
  let latest: { rows: Row[]; context: string; index: ValueIndex } | undefined;

  /** Indexes the rows that pass `context`, a query with a cursor in it. */
  function indexFor(rows: Row[], context: string): ValueIndex {
    if (context.trim() === CURSOR) {
      if (!fullIndexes.has(rows)) fullIndexes.set(rows, indexValues(rows, options.ideas));
      return fullIndexes.get(rows)!;
    }
    if (rows !== latest?.rows || context !== latest.context) {
      latest = { rows, context, index: new Map() };
      try {
        latest.index = indexValues(rowsAtCursor(rows, context, options), options.ideas);
      } catch {
        // The rest of the query is unfinished, so there is nothing to count yet.
      }
    }
    return latest.index;
  }

  return function suggest(
    rows: Row[],
    query: string,
    caret = query.length,
    unit = "card",
  ): Completion {
    const { start, end } = tokenAt(query, caret);
    const before = query.slice(0, start);
    const typedField = /(?:^|[\s!({[|])([a-z_]+)\s*(>=|<=|[=:<>])\s*$/i.exec(before);
    const field = typedField ? fold(typedField[1]) : "";
    const operator = typedField?.[2] ?? ":";

    const otherFilters = field ? before.replace(/[a-z_]+\s*(>=|<=|[=:<>])\s*$/i, "") : before;
    // An effect's fields describe one effect together, so there the cursor keeps its field.
    const cursor = effectFields.includes(field) ? ` ${field}:${CURSOR} ` : ` ${CURSOR} `;
    const index = new Map(indexFor(rows, otherFilters + cursor + query.slice(end)));
    if (cardNameIndex && (index.size || !before.trim())) {
      for (const name of relations) if (name !== "interacts") index.set(name, cardNameIndex);
    }

    const prefix = fold(query.slice(start, caret).replace(/^"|"$/g, ""));
    const rank = rankAgainst(prefix);
    const counted = (n: number) =>
      `${n} ${n === 1 ? unit : unit === "ability" ? "abilities" : "cards"}`;

    const candidates: Candidate[] = [
      ...(field ? [] : suggestFields(index, prefix, rank)),
      ...suggestValues(index, { field, operator, prefix, rank, counted, relations }),
    ];
    // Nothing matches as typed, so offer the cards whose names are spelled most like it.
    if (!candidates.length && cardNameIndex && (!field || cardNameFields.includes(field))) {
      for (const key of closestNames(prefix, [...cardNameIndex.keys()])) {
        const value = quote(cardNameIndex.get(key)!.value);
        candidates.push({
          label: `${field || "name"}:${value}`,
          insert: field ? value : `name:${value}`,
          detail: "Did you mean this?",
          score: 30,
        });
      }
    }

    const shown = candidates.sort(byScore).slice(0, 80);
    for (const candidate of shown) {
      if (!candidate.finds) continue;
      const { field, matches } = candidate.finds;
      const found = new Set<number>();
      for (const value of index.get(field)!.values()) {
        if (matches(value)) for (const row of value.rows) found.add(row);
      }
      candidate.count = found.size;
      candidate.detail = counted(found.size);
    }
    return {
      start,
      end,
      items: shown.filter((item) => !item.finds || item.count).sort(byScore),
    };
  };
}

const byScore = (a: Candidate, b: Candidate) =>
  a.score - b.score || (b.count ?? 0) - (a.count ?? 0);

/** The word or value the caret is in. An unfinished quote counts as one value. */
function tokenAt(query: string, caret: number) {
  const tokens = query.matchAll(
    /"(?:\\.|[^"\\])*"?|>=|<=|[(){}\[\]|:=!<>]|[^\s(){}\[\]|:=!<>"]+/gu,
  );
  let found = { start: caret, end: caret };
  for (const { 0: text, index } of tokens) {
    if (index > caret) break;
    const end = index + text.length;
    if (end >= caret && !isPunctuation(text)) found = { start: index, end };
  }
  return found;
}

const NO_MATCH = 3;

/** Scores a value against what was typed. Lower is better. */
function rankAgainst(prefix: string) {
  // A missing or extra double letter still finds the word, as in asymetric.
  const undoubled = (text: string) => text.replace(/(.)\1+/g, "$1");
  const loosePrefix = prefix.length > 3 ? undoubled(prefix) : null;
  return (key: string) => {
    if (key === prefix) return 0;
    if (key.startsWith(prefix)) return 1;
    if (key.includes(prefix)) return 2;
    if (loosePrefix && undoubled(key).startsWith(loosePrefix)) return 2.5;
    return NO_MATCH;
  };
}

function suggestFields(
  index: ValueIndex,
  prefix: string,
  rank: (key: string) => number,
): Candidate[] {
  const olderNames = Object.keys(olderFieldNames);
  const meant = olderNames.filter((name) => name.startsWith(prefix));
  const fields = prefix
    ? new Set([...index.keys(), ...meant.map((name) => olderFieldNames[name])])
    : firstFields;
  const found: Candidate[] = [];
  for (const field of fields) {
    const values = index.get(field);
    const names = prefix
      ? [field, ...olderNames.filter((name) => olderFieldNames[name] === field)]
      : [field];
    const best = Math.min(...names.map(rank));
    if (!values || best === NO_MATCH) continue;
    const label = field + ":";
    const detail =
      fieldHelp[field] ??
      (numericFields.has(field) ? "Numeric filter · =  <  >  <=  >=" : `${values.size} values`);
    found.push({ label, insert: label, detail, isField: true, score: best * 10 });
  }
  return found;
}

interface ValueRequest {
  field: string;
  operator: string;
  prefix: string;
  rank: (key: string) => number;
  counted: (n: number) => string;
  relations: string[];
}

function suggestValues(index: ValueIndex, request: ValueRequest): Candidate[] {
  const { field, operator, prefix, rank, counted, relations } = request;
  const holds = comparisons[operator];
  if (holds && !numericFields.has(field)) return [];
  const fields = field ? [field] : prefix ? bareWordFields : [];

  const found: Candidate[] = [];
  for (const [position, name] of fields.entries()) {
    for (const value of index.get(name)?.values() ?? []) {
      const match = rank(value.key);
      if (match === NO_MATCH) continue;
      const text = quote(value.value);
      const label = name + operator + text;
      let detail = counted(value.count);
      if (field === "text") detail = "Rules fragment";
      else if (relations.includes(name) && !value.count) detail = "";
      found.push({
        label,
        insert: field ? text : label,
        detail,
        score: match * 10 + 1 + position / 20,
        count: value.count,
        finds: alsoFinds(name, value, operator, field === "text"),
      });
    }
  }
  return found;
}

/** Counts what the search will find: everything in range for `cost>=3`, and longer values for some fields. */
function alsoFinds(
  field: string,
  value: IndexedValue,
  operator: string,
  isFragment: boolean,
): Candidate["finds"] {
  const holds = comparisons[operator];
  if (holds) return { field, matches: (other) => holds(Number(other.key), Number(value.key)) };
  if (operator === ":" && !isFragment && partialFields.has(field)) {
    return { field, matches: (other) => other.key.includes(value.key) };
  }
}

const valuesWithCounts = (pairs: [string, number][]) =>
  new Map(
    pairs.map(([value, count]): [string, IndexedValue] => [
      fold(value),
      { value, key: fold(value), count, rows: [] },
    ]),
  );

/** Counts distinct cards, never the number of times one card has a value. */
function indexValues(rows: Row[], ideas: SuggesterOptions["ideas"]): ValueIndex {
  const index: ValueIndex = new Map();
  const addAll = (fields: string[], holder: object, row: number) => {
    for (const field of fields) {
      for (const value of [(holder as Record<string, unknown>)[field]].flat()) {
        if (value == null || value === "" || typeof value === "object") continue;
        if (!index.has(field)) index.set(field, new Map());
        const values = index.get(field)!;
        const key = fold(value);
        if (!values.has(key)) values.set(key, { value: String(value), key, count: 0, rows: [] });
        const entry = values.get(key)!;
        if (entry.rows.at(-1) === row) continue;
        entry.count++;
        entry.rows.push(row);
      }
    }
  };

  const printedFields = cardFields.filter((field) => !["text", "in", "picked"].includes(field));
  rows.forEach((row, i) => {
    addAll(printedFields, row.fields, i);
    for (const { terms } of row.seen) for (const term of terms) addAll(effectFields, term, i);
    for (const ability of row.abilities) {
      addAll(abilityFields, ability, i);
      for (const term of ability.terms) addAll(termFields, term, i);
    }
  });

  const words = index.get("word");
  if (words) index.set("text", words);
  const counts = ideas?.(rows);
  if (counts?.length) index.set("interacts", valuesWithCounts(counts));
  return index;
}

/**
 * The rows that pass every other filter, cut down to the abilities and terms the cursor could be
 * about. Inside brackets that is fewer than all of them.
 */
function rowsAtCursor(rows: Row[], context: string, options: CompileOptions): Row[] {
  let scopes: Scope[] = [];
  const visit = compile(context + missingBrackets(context), {
    ...options,
    hasCollection: true,
    collect: (scope) => scopes.push(scope),
  });

  const found: Row[] = [];
  for (const row of rows) {
    scopes = [];
    visit(row);
    if (!scopes.length) continue;
    if (!scopes[0].ability) {
      found.push(row);
      continue;
    }
    const termsByAbility = new Map<EffectGroup, EffectGroup["terms"]>();
    for (const { ability, term } of scopes) {
      if (!ability) continue;
      if (!termsByAbility.has(ability)) termsByAbility.set(ability, []);
      if (term) termsByAbility.get(ability)!.push(term);
    }
    const abilities = [...termsByAbility].map(([ability, terms]) =>
      terms.length ? { ...ability, terms } : ability,
    );
    found.push({ ...row, seen: [], abilities: abilities as Ability[] });
  }
  return found;
}

/** Closes the brackets a half-typed query leaves open. */
function missingBrackets(query: string): string {
  const closing: Record<string, string> = { "(": ")", "[": "]", "{": "}" };
  const open: string[] = [];
  for (const [token] of query.matchAll(/"(?:\\.|[^"\\])*"|[()[\]{}]/gu)) {
    if (closing[token]) open.push(closing[token]);
    else if (token.length === 1) open.pop();
  }
  return open.reverse().join("");
}
