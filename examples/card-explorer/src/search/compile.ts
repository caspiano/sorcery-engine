import {
  abilityFields,
  cardFields,
  comparisons,
  effectFields,
  fieldNamed,
  numericFields,
  partialFields,
  relationFields,
  termFields,
  valueNamed,
} from "../data/fields";
import { isMechanic } from "../data/mechanics";
import { fold, spellingSlips } from "../data/names";
import type { Effect, EffectGroup, Row } from "../data/types";
import { CURSOR, isPunctuation, tokenise, unquote } from "./syntax";

/** What a filter is looking at: a card, one of its abilities, or one term of that ability. */
export interface Scope {
  row: Row;
  ability?: EffectGroup;
  term?: Effect;
}

type Filter = (scope: Scope) => boolean;

export interface CompileOptions {
  /** Finds the cards for `counters:`, `with:` and the other relation fields. */
  relate?: (field: string, value: string) => { has(name: string): boolean };
  /** Whether `owned` is known. */
  hasCollection?: boolean;
  /** Receives whatever passes the other filters where the query has a cursor. */
  collect?: (scope: Scope) => void;
}

export class QueryError extends Error {}

export class UnknownFieldError extends QueryError {
  constructor(
    readonly field: string,
    /** The field that was probably meant. */
    readonly suggestion?: string,
  ) {
    super(`Unknown field ${field}` + (suggestion ? `. Did you mean ${suggestion}?` : ""));
  }
}

/**
 * Compiles a query into a test for a row. Throws a `QueryError` if the query makes no sense.
 *
 *     water type:minion        both
 *     (ward | stealth)         either
 *     !type:site               not
 *     {op:Read op:Write}       one ability with both
 *     [reads:water scope:here] one term with both
 */
export function compile(query: string, options: CompileOptions = {}): (row: Row) => boolean {
  const filter = new Parser(query, options).parse();
  return (row) => filter({ row });
}

class Parser {
  private readonly tokens: string[];
  private readonly cursor: number;
  private position = 0;

  constructor(
    query: string,
    private readonly options: CompileOptions,
  ) {
    this.tokens = tokenise(query).map((token) => token.text);
    this.cursor = options.collect ? this.tokens.indexOf(CURSOR) : -1;
  }

  parse(): Filter {
    if (!this.tokens.length) return () => true;
    const filter = this.either("card");
    if (this.position !== this.tokens.length) throw new QueryError("Unexpected " + this.current);
    return filter;
  }

  private get current() {
    return this.tokens[this.position];
  }

  private take(text: string): boolean {
    if (this.current !== text) return false;
    this.position++;
    return true;
  }

  private expect(text: string) {
    if (!this.take(text)) {
      throw new QueryError(`Expected ${text} near ${this.current || "end"}`);
    }
  }

  /** Whether the part of the query read since `start` has the cursor in it. */
  private passedCursor(start: number): boolean {
    return start <= this.cursor && this.cursor < this.position;
  }

  /** Filters separated by `|`. */
  private either(level: Level): Filter {
    const filters: Filter[] = [];
    let focus: Filter | undefined;
    do {
      const start = this.position;
      const filter = this.all(level);
      if (this.passedCursor(start)) focus = filter;
      filters.push(filter);
    } while (this.take("|"));
    return focus ?? ((scope) => filters.some((filter) => filter(scope)));
  }

  /** Filters side by side. */
  private all(level: Level): Filter {
    const filters: Filter[] = [];
    let focus: Filter | undefined;
    let effect: EffectFilter | undefined;
    do {
      const start = this.position;
      const hasChoices = this.startsEffectChoices();
      let filter: Filter;
      if (hasChoices || this.startsEffect(start)) {
        // In one list, these describe the same effect. Repeating a field starts another effect.
        const field = fold(this.tokens[hasChoices ? start + 1 : start]);
        if (!effect || effect.fields.has(field)) {
          effect = new EffectFilter(this.options.collect);
          filters.push(effect.test);
        }
        effect.fields.add(field);
        if (hasChoices) this.readEffectChoices(effect, field);
        else this.readEffect(effect, field);
        filter = effect.test;
      } else {
        filter = this.single(level);
        filters.push(filter);
      }
      if (this.passedCursor(start)) focus = filter;
    } while (this.current !== undefined && !isOneOf(this.current, ")", "]", "}", "|"));

    // Suggestions need every other filter to have passed first.
    const ordered = focus ? [...filters.filter((filter) => filter !== focus), focus] : filters;
    return (scope) => ordered.every((filter) => filter(scope));
  }

  private single(level: Level): Filter {
    const start = this.position;
    if (start === this.cursor) {
      this.position++;
      return (scope) => {
        this.options.collect?.(scope);
        // Not a match, so the search goes on to every other ability and term.
        return false;
      };
    }
    if (this.take("!")) {
      const filter = this.single(level);
      return this.passedCursor(start) ? filter : (scope) => !filter(scope);
    }
    if (this.take("(")) {
      const filter = this.either(level);
      this.expect(")");
      return filter;
    }
    if (this.take("{")) return this.oneAbility(level);
    if (this.take("[")) return this.oneTerm(level);
    if (this.startsEffect(start)) {
      const effect = new EffectFilter(this.options.collect);
      this.readEffect(effect, fold(this.tokens[start]));
      return effect.test;
    }
    return this.comparison();
  }

  private oneAbility(level: Level): Filter {
    if (level !== "card") throw new QueryError("Ability groups belong at card level");
    const filter = this.either("ability");
    this.expect("}");
    return ({ row }) => row.abilities.some((ability) => filter({ row, ability }));
  }

  private oneTerm(level: Level): Filter {
    if (level === "term") throw new QueryError("Term groups cannot nest");
    const filter = this.either("term");
    this.expect("]");
    return (scope) =>
      abilitiesIn(scope).some((ability) =>
        ability.terms.some((term) => filter({ row: scope.row, ability, term })),
      );
  }

  /** A bare word, or a field, an operator and a value. */
  private comparison(): Filter {
    let field = "";
    let operator = ":";
    if (isOneOf(this.tokens[this.position + 1], "=", ":", ">", "<", ">=", "<=")) {
      field = fieldNamed(fold(this.current));
      operator = this.tokens[this.position + 1];
      this.position += 2;
    }
    const value = this.value(field);
    if (!field) return ({ row }) => String(row.fields.search).includes(value);
    if (relationFields.includes(field)) return this.relation(field, operator, value);
    if (field === "owned" && !this.options.hasCollection) {
      throw new QueryError("No collection is loaded, so owned copies are unknown");
    }
    if (numericFields.has(field)) return numberFilter(field, operator, value);

    const known = [...cardFields, ...abilityFields, ...termFields, ...relationFields];
    if (!known.includes(field)) throw new UnknownFieldError(field, nearestField(field, known));
    requireEquality(operator);
    return textFilter(field, operator, value);
  }

  private relation(field: string, operator: string, value: string): Filter {
    if (!this.options.relate) throw new QueryError(`${field}: needs the related-card lookup`);
    requireEquality(operator);
    const found = this.options.relate(field, value);
    return ({ row }) => found.has(row.card.name);
  }

  private value(field: string): string {
    const text = this.tokens[this.position++];
    if (!text || isPunctuation(text)) throw new QueryError("Expected a value for " + field);
    const value = valueNamed(field, fold(unquote(text)));
    if (!value) throw new QueryError("Empty search value");
    return value;
  }

  private startsEffect(at: number): boolean {
    return (
      effectFields.includes(fold(this.tokens[at] ?? "")) &&
      isOneOf(this.tokens[at + 1], ":", "=") &&
      this.tokens[at + 2] !== undefined
    );
  }

  /** Whether `(does:kills | does:destroys)` comes next, which still describes one effect. */
  private startsEffectChoices(): boolean {
    let at = this.position;
    if (this.tokens[at] !== "(" || !this.startsEffect(at + 1)) return false;
    const field = fold(this.tokens[at + 1]);
    do {
      const sameField = this.startsEffect(at + 1) && fold(this.tokens[at + 1]) === field;
      if (!sameField || at + 3 === this.cursor) return false;
      at += 4;
    } while (this.tokens[at] === "|");
    return this.tokens[at] === ")";
  }

  private readEffect(effect: EffectFilter, field: string) {
    this.position += 2;
    if (this.position === this.cursor) {
      this.position++;
      effect.hasCursor = true;
    } else effect.require(field, [this.value(field)]);
  }

  private readEffectChoices(effect: EffectFilter, field: string) {
    const values: string[] = [];
    do {
      this.position += 3;
      values.push(this.value(field));
    } while (this.current === "|");
    this.expect(")");
    effect.require(field, values);
  }
}

type Level = "card" | "ability" | "term";

/** Finds one effect that passes every `does:`, `to:` and `symmetry:` filter. */
class EffectFilter {
  readonly fields = new Set<string>();
  hasCursor = false;
  private readonly checks: ((effect: Effect) => boolean)[] = [];

  constructor(private readonly collect?: (scope: Scope) => void) {}

  require(field: string, values: string[]) {
    this.checks.push((effect) =>
      field === "does"
        ? effect.does.some((mechanic) => values.some((value) => isMechanic(mechanic, value)))
        : effect[field as "to" | "symmetry"].some((name) => values.includes(fold(name))),
    );
  }

  readonly test = ({ row, ability, term }: Scope): boolean => {
    const passes = (effect: Effect) => this.checks.every((check) => check(effect));
    const groups = ability ? [ability] : [...row.abilities, ...row.seen];
    const termsOf = (group: EffectGroup) => (term ? [term] : group.terms);
    if (this.hasCursor) {
      for (const group of groups) {
        for (const effect of termsOf(group).filter(passes)) {
          this.collect?.({ row, ability: group, term: effect });
        }
      }
      return false;
    }
    return term ? passes(term) : groups.some((group) => group.terms.some(passes));
  };
}

const isOneOf = (text: string | undefined, ...options: string[]) =>
  text !== undefined && options.includes(text);

const abilitiesIn = ({ row, ability }: Scope) => (ability ? [ability] : row.abilities);

const valueOf = (holder: object, field: string) => (holder as Record<string, unknown>)[field];

function requireEquality(operator: string) {
  if (operator !== ":" && operator !== "=") {
    throw new QueryError("Ordering requires a numeric field");
  }
}

function nearestField(field: string, known: string[]): string | undefined {
  const [nearest] = known
    .map((name) => ({ name, slips: spellingSlips(field, name) }))
    .sort((a, b) => a.slips - b.slips);
  return nearest.slips < 2 ? nearest.name : undefined;
}

/** Applies a check to the field wherever it lives: on the card, its abilities or their terms. */
function fieldFilter(field: string, matches: (value: unknown) => boolean): Filter {
  if (cardFields.includes(field)) return ({ row }) => matches(row.fields[field]);
  if (abilityFields.includes(field)) {
    return (scope) => abilitiesIn(scope).some((ability) => matches(valueOf(ability, field)));
  }
  return (scope) => {
    if (scope.term) return matches(valueOf(scope.term, field));
    return abilitiesIn(scope).some((ability) =>
      ability.terms.some((term) => matches(valueOf(term, field))),
    );
  };
}

function textFilter(field: string, operator: string, wanted: string): Filter {
  const partial = operator === ":" && partialFields.has(field);
  return fieldFilter(field, (value) =>
    [value]
      .flat()
      .some(
        (item) => item != null && (partial ? fold(item).includes(wanted) : fold(item) === wanted),
      ),
  );
}

function numberFilter(field: string, operator: string, wanted: string): Filter {
  const holds = comparisons[operator] ?? ((a: number, b: number) => a === b);
  const compare = (value: unknown, limit: unknown) =>
    value != null && limit != null && holds(value as number, limit as number);

  // Another number on the card works too, as in `power>cost`.
  const isCardNumber = (name: string) => numericFields.has(name) && cardFields.includes(name);
  const other = fieldNamed(wanted);
  if (isCardNumber(field) && isCardNumber(other)) {
    return ({ row }) => compare(row.fields[field], row.fields[other]);
  }
  if (!/^-?\d+$/.test(wanted)) throw new QueryError("Expected a number for " + field);
  return fieldFilter(field, (value) => compare(value, Number(wanted)));
}
