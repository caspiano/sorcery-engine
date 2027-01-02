import { fieldNamed, numericFields, partialFields, valueNamed } from "../data/fields";
import { fold } from "../data/names";
import { isPunctuation, quote, tokenise, unquote } from "./syntax";

/**
 * The query text is the only thing the page saves. These functions read filters back out of it and
 * put them in again.
 */

export type FilterState = "included" | "excluded";

export interface FieldSelection {
  values: Map<string, FilterState>;
  /** A card must have every included value, and not just one of them. */
  matchAll: boolean;
}

export interface Filters {
  /** The part of the query that is not a simple filter. */
  text: string;
  selections: Map<string, FieldSelection>;
}

export interface QueryPart {
  tokens: string[];
  text: string;
}

/** One filter as a query, such as `type:Site`. */
export const fieldTerm = (field: string, value: string) =>
  field + (partialFields.has(field) ? "=" : ":") + quote(value);

/** Writes filters as a query, optionally without one field. */
export function joinFilters({ text, selections }: Filters, withoutField?: string): string {
  const parts: string[] = [];
  for (const [field, { values, matchAll }] of selections) {
    if (field === withoutField) continue;
    const included: string[] = [];
    for (const [value, state] of values) {
      const term = fieldTerm(field, value);
      if (state === "excluded") parts.push("!" + term);
      else included.push(term);
    }
    if (matchAll || included.length === 1) parts.push(...included);
    else if (included.length) parts.push(`(${included.join(" | ")})`);
  }
  const typed = text.trim();
  if (!parts.length) return text;
  if (typed) parts.unshift(typed.includes("|") ? `(${typed})` : typed);
  return parts.join(" ");
}

/** Splits a query into its top-level parts. Returns null if it is malformed or has a top-level `|`. */
export function splitQuery(query: string): QueryPart[] | null {
  const tokens = tokenise(query);
  const textAt = (index: number) => tokens[index]?.text ?? "";
  const parts: QueryPart[] = [];
  let position = 0;
  while (position < tokens.length) {
    const first = position;
    while (textAt(position) === "!") position++;
    if (!textAt(position) || textAt(position) === "|") return null;

    if (closingBracket[textAt(position)]) {
      const end = endOfGroup(tokens, position);
      if (end === null) return null;
      position = end;
    } else {
      if (isPunctuation(textAt(position))) return null;
      position++;
      if (["=", ":", ">", "<", ">=", "<="].includes(textAt(position))) {
        position++;
        if (!textAt(position) || isPunctuation(textAt(position))) return null;
        position++;
      }
    }
    const last = tokens[position - 1];
    parts.push({
      tokens: tokens.slice(first, position).map((token) => token.text),
      text: query.slice(tokens[first].start, last.start + last.text.length),
    });
  }
  return parts;
}

const closingBracket: Record<string, string | undefined> = { "(": ")", "[": "]", "{": "}" };

/** The position after the bracket that closes the one at `start`, or null if none does. */
function endOfGroup(tokens: { text: string }[], start: number): number | null {
  const open: string[] = [];
  for (let position = start; position < tokens.length; position++) {
    const { text } = tokens[position];
    const closing = closingBracket[text];
    if (closing) open.push(closing);
    else if ([")", "]", "}"].includes(text) && open.pop() !== text) return null;
    if (!open.length) return position + 1;
  }
  return null;
}

/**
 * Reads the simple filters out of a query. `spellingOf` returns the stored spelling of a folded
 * value, or undefined to leave the term as text.
 */
export function readFilters(
  query: string,
  spellingOf: (field: string, value: string) => string | undefined,
): Filters {
  const selections: Filters["selections"] = new Map();
  const parts = splitQuery(query);
  if (!parts) return { text: query, selections };

  const has = ({ field, value }: Choice) => !!selections.get(field)?.values.has(value);
  const select = ({ field, value }: Choice, state: FilterState) => {
    if (!selections.has(field)) selections.set(field, { values: new Map(), matchAll: false });
    selections.get(field)!.values.set(value, state);
  };

  const rest: string[] = [];
  /** How many alternatives the last filter on each field had. */
  const alternatives = new Map<string, number>();
  for (const { tokens, text } of parts) {
    if (tokens[0] === "!") {
      const choice = readChoice(tokens.slice(1), spellingOf);
      // One value can't be both required and excluded in the sidebar.
      if (choice && !has(choice)) select(choice, "excluded");
      else rest.push(text);
      continue;
    }
    const choices = readChoices(tokens, spellingOf);
    const field = choices?.[0].field;
    const simple = choices?.every((choice) => choice.field === field && !has(choice));
    // One group of alternatives, or several single values that must all match. Mixtures stay as text.
    const before = alternatives.get(field ?? "") ?? 0;
    const combines = !before || (before === 1 && choices?.length === 1);
    if (choices && field && simple && combines) {
      for (const choice of choices) select(choice, "included");
      if (before) selections.get(field)!.matchAll = true;
      alternatives.set(field, choices.length);
    } else rest.push(text);
  }
  return selections.size ? { text: rest.join(" "), selections } : { text: query, selections };
}

interface Choice {
  field: string;
  value: string;
}

export type SpellingOf = (field: string, value: string) => string | undefined;

/** Reads `type:Site` or `(type:Site | type:Aura)`. Returns null for anything else. */
export function readChoices(tokens: string[], spellingOf: SpellingOf): Choice[] | null {
  if (tokens[0] !== "(") {
    const choice = readChoice(tokens, spellingOf);
    return choice && [choice];
  }
  const choices: Choice[] = [];
  for (let i = 1; i < tokens.length; i += 4) {
    const choice = readChoice(tokens.slice(i, i + 3), spellingOf);
    if (!choice || !["|", ")"].includes(tokens[i + 3])) return null;
    choices.push(choice);
  }
  return choices.length ? choices : null;
}

function readChoice(tokens: string[], spellingOf: SpellingOf): Choice | null {
  if (tokens.length !== 3) return null;
  const [name, operator, text] = tokens;
  const field = fieldNamed(fold(name));
  // For these fields a colon also finds longer values, which a tick in the sidebar would not.
  if (operator !== "=" && (operator !== ":" || partialFields.has(field))) return null;
  const raw = tryUnquote(text);
  if (raw === undefined || (numericFields.has(field) && !/^-?\d+$/.test(raw))) return null;
  const value = spellingOf(field, valueNamed(field, fold(raw)));
  return value === undefined ? null : { field, value };
}

function tryUnquote(text: string): string | undefined {
  try {
    return unquote(text);
  } catch {
    return undefined;
  }
}

export const hasPart = (query: string, text: string) =>
  !!splitQuery(query)?.some((part) => part.text === text);

/** Adds or removes one whole top-level part and leaves everything else alone. */
export function togglePart(query: string, text: string): string {
  const parts = splitQuery(query);
  if (parts?.some((part) => part.text === text)) {
    return parts
      .filter((part) => part.text !== text)
      .map((part) => part.text)
      .join(" ");
  }
  return addPart(query, text, !parts);
}

export function addPart(query: string, text: string, group = query.includes("|")): string {
  const typed = query.trim();
  if (!typed) return text;
  return `${group ? `(${typed})` : typed} ${text}`;
}

/** The first related-card term, such as `counters:Cherubim`. It decides the ranking. */
export function findRelation(query: string, fields: string[]) {
  for (const { tokens, text } of splitQuery(query) ?? []) {
    const [field, operator, value] = tokens;
    if (tokens.length !== 3 || ![":", "="].includes(operator)) continue;
    if (!fields.includes(fold(field))) continue;
    const name = tryUnquote(value);
    if (name !== undefined) return { field: fold(field), value: name, text };
  }
  return null;
}
