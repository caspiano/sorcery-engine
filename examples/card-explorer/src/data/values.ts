import { abilityFields, cardFields, effectFields } from "./fields";
import { fold } from "./names";
import type { Row } from "./types";

/** The values a row has for a field. Mechanics include what test games saw. */
export function valuesOf(row: Row, field: string): string[] {
  const values = allValues(row, field)
    .flat()
    .filter((value) => value != null);
  return [...new Set(values.map(String))];
}

function allValues({ fields, abilities, seen }: Row, field: string): unknown[] {
  if (cardFields.includes(field)) return [fields[field]];
  const read = (holder: object) => (holder as Record<string, unknown>)[field];
  if (abilityFields.includes(field)) return abilities.map(read);
  const groups = effectFields.includes(field) ? [...abilities, ...seen] : abilities;
  return groups.flatMap((group) => group.terms.map(read));
}

/** Finds how the cards spell a folded value of a field. */
export function createSpelling(rows: Row[]) {
  const spellings = new Map<string, Map<string, string>>();
  return (field: string, value: string): string | undefined => {
    if (!spellings.has(field)) {
      const values = rows.flatMap((row) => valuesOf(row, field));
      spellings.set(field, new Map(values.map((name) => [fold(name), name])));
    }
    return spellings.get(field)!.get(value);
  };
}
