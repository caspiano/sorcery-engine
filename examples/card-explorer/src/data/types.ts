import type { DeckRule } from "../deck/rules";

/** A card from `cards/catalogue.json`, joined with the engine's analysis by `build.ts`. */
export interface Card {
  name: string;
  type: string;
  text: string;
  rarity: string | null;
  cost: number | null;
  attack: number | null;
  defence: number | null;
  life: number | null;
  elements: string[];
  thresholds: Record<string, number>;
  subtypes: string[];
  keywords: Record<string, unknown>;
  sets: string[];
  token: boolean;
  /** The basic site that a trap is played as. */
  disguise: string | null;
  /** What it changes about building a deck. */
  deckRules: DeckRule[];
  /** Image file name. Tokens have none. */
  art?: string;
  abilities: AnalysedAbility[];
  /** What test games saw the card do. Empty without extra data. */
  seen: SeenChange[];
  /** Kinds of card it can affect or remove, from the same games. */
  hits: string[];
  removes: string[];
  /** Copies somebody owns, which only their browser knows. */
  owned?: number;
}

/** [what, side, kind, least, most, only, times, stage] */
export type SeenChange = [string, string, string, number, number, string, number, string];

/** One ability as `codegen --analysis` describes it. */
export interface AnalysedAbility {
  key: string;
  text: string;
  binding: string;
  checkpoint: string;
  coverage: string;
  consumer: string;
  /** What the ability does. Each action points at the term that does it. */
  does: Action[];
  /** Every step the engine takes, including checks and payments. */
  terms: EngineTerm[];
}

export interface Action {
  verb: string;
  resource?: string;
  role: string;
  step: number;
  targeted?: boolean;
  quantity?: Quantity;
}

export interface Quantity {
  min: number;
  max: number | null;
}

export interface EngineTerm {
  op: string | Record<string, unknown>;
  role: string;
  scope: string;
  mode: string;
  branch: string;
  duration: string;
  conditions?: string[];
  quantity?: Quantity;
  layer?: string;
  read_at?: string;
  exact_at?: string;
  local_read?: boolean;
}

/** The searchable wording of one effect: what it does, to whom, and whether it is even-handed. */
export interface Effect {
  does: string[];
  to: string[];
  symmetry: string[];
}

/** An engine term with its operation unpacked, so each part can be searched. */
export interface Term extends Omit<EngineTerm, "op">, Effect {
  op: string;
  arg: string[];
  /** Operation and arguments, such as `Write.Location.Replace`. */
  effect: string;
  condition: string[];
  reads: string | null;
  payment: string | null;
  otherread: string | null;
  writes: string | null;
  min?: number;
  max?: number | null;
}

export interface EffectGroup {
  terms: Effect[];
}

export interface Ability extends Omit<AnalysedAbility, "terms"> {
  /** When it runs, such as `Genesis`. */
  hook: string;
  terms: Term[];
  /** Everything the `ability:` field looks through. */
  ability: string[];
}

/** A card, or one of its abilities, prepared for searching. */
export interface Row {
  card: Card;
  fields: Record<string, unknown>;
  abilities: Ability[];
  seen: EffectGroup[];
}

/** What the engine cannot know. See "More data" in the README. */
export interface RelatedData {
  names: string[];
  lists?: number;
  players?: number;
  until?: string;
  with?: Record<string, number[]>;
  mix?: Record<string, number[]>;
  similar?: Record<string, number[]>;
  reasons?: string[];
  duels?: Duels;
  matchups?: {
    games: number;
    until: string;
    /** Avatar to [rival, wins, games, expected win rate]. */
    rows: Record<string, [string, number, number, number][]>;
  };
}

export interface Duels {
  /** [way, level, reason] */
  lines: [string, number, string][];
  /** Answering card to [line, packed card numbers]. */
  answers: Record<string, [number, string][]>;
  absent: string[];
}

export interface PageData {
  cards: Card[];
  related: RelatedData;
  meta: { engine: string; images: string; boards?: number };
}
