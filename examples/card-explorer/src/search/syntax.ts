/** A quoted value, an operator, a bracket or a bare word. */
const token = /"(?:\\.|[^"\\])*"|>=|<=|[(){}\[\]|:=!<>]|[^\s(){}\[\]|:=!<>"]+/gu;

export const tokenise = (source: string) =>
  [...source.matchAll(token)].map((match) => ({ text: match[0], start: match.index }));

/** Brackets and operators, which can't be a value. */
export const isPunctuation = (text: string) => /^[(){}\[\]|:=!<>]/.test(text);

/** Puts quotes around a value the query language would otherwise split. */
export const quote = (value: string) =>
  value === "" || /[\s(){}\[\]|:=!<>"]/u.test(value) ? JSON.stringify(value) : value;

export const unquote = (text: string): string => (text.startsWith('"') ? JSON.parse(text) : text);

/** Stands for the term being typed, so suggestions can ask what would fit there. */
export const CURSOR = "\x01";
