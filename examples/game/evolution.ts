import { existsSync, readFileSync, writeFileSync, renameSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import {
  validateDeck,
  type JsCard,
  type JsDeckSpec,
  type JsGameConfig,
} from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import { cardId } from "./cards";
import { ask, modelPlayer, usage, type Usage } from "./agents";
import { trial, combine, type Metrics, type Cards, type Trial } from "./trial";
import type { History, RecordGame } from "./history";

export type Mode = "local" | "advisor" | "modelPlayer";
type Swap = { out: number; into: number; copies: number; hypothesis: string; review: string };
type Result = { wins: number; draws: number; losses: number; incomplete: number; points: number };
type Revision = {
  parent: number;
  proposed: number;
  swap: Swap;
  adopted: boolean;
  control: Result;
  candidate: Result;
  headToHead: Result;
  before: Metrics;
  after: Metrics;
};
type Fixture = {
  id: string;
  first: number;
  seed: number;
  variant: number;
  winner: number | null;
  over: boolean;
  turns: number;
  moves: number;
};
type Generation = { number: number; seats: Revision[]; games: Fixture[]; usage: Usage };
type Series = { source: string; mode: Mode; rounds: Generation[] };
type Pair = [JsDeckSpec, JsDeckSpec];
const seats = [0, 1] as const;
export function score(games: Fixture[], seat: number, variant: number): Result {
  const r = { wins: 0, draws: 0, losses: 0, incomplete: 0, points: 0 };
  for (const g of games.filter((g) => g.variant === variant)) {
    if (!g.over) r.incomplete++;
    else if (g.winner == null) r.draws++;
    else if (g.winner === seat) r.wins++;
    else r.losses++;
  }
  r.points = r.wins + r.draws / 2;
  return r;
}
export function promote(control: Result, candidate: Result, duel: Result) {
  if (control.incomplete || candidate.incomplete || duel.incomplete) return false;
  const difference = candidate.points - control.points;
  const direct = duel.wins - duel.losses;
  return direct >= 0 && difference >= 0 && (direct > 0 || difference > 0);
}

export function replace(deck: JsDeckSpec, swap: Swap): JsDeckSpec {
  let remaining = swap.copies;
  const spellbook = deck.spellbook.map((card) => {
    if (cardId(card) === swap.out && remaining > 0) {
      remaining--;
      return swap.into;
    }
    return card;
  });
  if (remaining || swap.copies < 1 || swap.out === swap.into) throw Error("Invalid substitution");
  return { ...deck, spellbook };
}

function lineage(source: RecordGame, series: Series) {
  const decks: Pair = [...source.config.decks];
  const versions = [0, 0];
  for (const round of series.rounds)
    for (const seat of seats) {
      const r = round.seats[seat];
      if (r.adopted) {
        decks[seat] = replace(decks[seat], r.swap);
        versions[seat] = r.proposed;
      }
    }
  return { decks, versions };
}

function checkDeck(deck: JsDeckSpec, cards: Cards) {
  const name = (card: JsCard) => {
    const mark = typeof card === "number" ? 0 : card[2];
    const square = "ABCDE"[(mark - 1) % 5] + Math.ceil(mark / 5);
    return cards.get(cardId(card))!.name + (mark ? ` [X=${square}]` : "");
  };
  const names = (pile: JsCard[], zone: "Avatar" | "Spellbook" | "Atlas" | "Collection") =>
    pile.map((card) => ({ zone, name: name(card), quantity: 1 }));
  const errors = validateDeck("Constructed", [
    ...names([deck.avatar], "Avatar"),
    ...names(deck.spellbook, "Spellbook"),
    ...names(deck.atlas, "Atlas"),
    ...names(deck.collection, "Collection"),
  ]);
  if (errors.length) throw Error(errors.join(", "));
}

// Compare only one changed spell at a time. The opponent and seat stay fixed.
async function propose(
  deck: JsDeckSpec,
  stats: Metrics,
  previous: Revision[],
  cards: Cards,
  mode: Mode,
  signal: AbortSignal,
  meter: Usage,
): Promise<Swap> {
  const spells = deck.spellbook.map(cardId);
  const current = [...new Set(spells)];
  const elements = new Set(
    (deck.atlas.length ? deck.atlas.map(cardId) : spells).flatMap((id) => cards.get(id)?.elements ?? []),
  );
  const pool = [...cards.keys()].filter((id) => {
    const c = cards.get(id)!;
    return (
      !current.includes(id) &&
      c.rarity === "Ordinary" &&
      c.type === "Minion" &&
      c.cost != null &&
      c.cost <= 4 &&
      c.elements.every((e) => elements.has(e))
    );
  });
  const blocked = (id: number) => {
    const row = stats.cards[id];
    return row ? row.held - row.playable : 0;
  };
  const priority = (id: number) =>
    blocked(id) * 3 - (stats.cards[id]?.played ?? 0) + (cards.get(id)?.cost ?? 0) / 10;
  current.sort((a, b) => priority(b) - priority(a));
  const value = (id: number) => {
    const c = cards.get(id)!;
    return (
      ((c.attack ?? 0) + (c.defence ?? 0)) / (1 + c.cost) -
      (/unless|must be cast|can.t attack|cannot attack/i.test(c.text) ? 2 : 0)
    );
  };
  pool.sort((a, b) => value(b) - value(a));
  const eligible = pool.filter((into) => {
    try {
      checkDeck(replace(deck, { out: current[0], into, copies: 1, review: "", hypothesis: "" }), cards);
      return true;
    } catch {
      return false;
    }
  });
  const candidates = current.flatMap((out) =>
    eligible
      .filter((into) => !previous.some((p) => p.swap.out === out && p.swap.into === into))
      .map((into) => ({ out, into })),
  );
  if (!candidates.length) throw Error("No untested substitutions for this deck.");
  let { out, into } = candidates[0];
  let review = "",
    hypothesis = "";
  if (mode !== "local") {
    const describe = (id: number) => ({
      id,
      ...cards.get(id),
      copies: spells.filter((c) => c === id).length,
      opportunities: stats.cards[id],
    });
    const reply = await ask(
      "You are designing one Sorcery deck. Review its performance and select one untested swap from the supplied list. held and playable count own turns; played counts casts. Avoid unsupported conclusions. Return one brief sentence each for the observation and testable hypothesis. Pick a zero-based swap index.",
      {
        avatar: cards.get(cardId(deck.avatar))?.name,
        turns: stats.turns,
        spent: stats.spent,
        unused: stats.unused,
        spells: current.map(describe),
        alternatives: eligible.map(describe),
        swaps: candidates,
        memory: previous.slice(-8).map((p) => ({
          swap: p.swap,
          kept: p.adopted,
          parent: p.control,
          trial: p.candidate,
          headToHead: p.headToHead,
        })),
      },
      {
        index: { type: "integer", minimum: 0, maximum: candidates.length - 1 },
        review: { type: "string" },
        hypothesis: { type: "string" },
      },
      signal,
      meter,
    );
    ({ out, into } = candidates[reply.index]);
    review = reply.review;
    hypothesis = reply.hypothesis;
  } else {
    const a = cards.get(out)!,
      b = cards.get(into)!;
    review = stats.cards[out]?.held
      ? `${a.name} had no legal play on ${blocked(out)} of ${stats.cards[out].held} turns in hand.`
      : `${a.name} was not held through an observed turn.`;
    hypothesis = `Test whether ${b.name} (${b.cost} mana, ${b.attack ?? 0} attack) improves the match score in the same deals.`;
  }
  const swap = {
    out,
    into,
    copies: Math.min(4, spells.filter((c) => c === out).length),
    hypothesis,
    review,
  };
  checkDeck(replace(deck, swap), cards);
  return swap;
}

export class Evolution {
  private series: Series[] = [];
  private controller?: AbortController;
  progress = { running: false, message: "", done: 0, total: 0, usage: usage() };
  constructor(
    private history: History,
    private cards: Cards,
    private dir: string,
  ) {
    mkdirSync(dir, { recursive: true });
    const file = join(dir, "series.json");
    if (existsSync(file)) this.series = JSON.parse(readFileSync(file, "utf8"));
  }
  state() {
    return { series: this.series, progress: this.progress };
  }
  stop() {
    this.controller?.abort();
  }
  decks(source: string, mode: Mode) {
    const game = this.history.get(source);
    const series = this.series.find((s) => s.source === source && s.mode === mode);
    if (!game || !series?.rounds.length) throw Error("No tested decks");
    return lineage(game, series).decks;
  }
  async run(sourceId: string, mode: Mode, generations: number, pairs: number) {
    if (this.progress.running) throw Error("Already running");
    if (
      !["local", "advisor", "modelPlayer"].includes(mode) ||
      !Number.isInteger(generations) ||
      generations < 1 ||
      generations > 10 ||
      !Number.isInteger(pairs) ||
      pairs < 1 ||
      pairs > 10
    )
      throw Error("Invalid series settings");
    const source = this.history.get(sourceId);
    if (!source?.over || source.benchmark) throw Error("Choose a finished match");
    const series: Series = this.series.find((s) => s.source === sourceId && s.mode === mode) ?? {
      source: sourceId,
      mode,
      rounds: [],
    };
    this.controller = new AbortController();
    const signal = this.controller.signal;
    this.progress = {
      running: true,
      message: "Reviewing the starting match",
      done: 0,
      total: generations * pairs * 14,
      usage: usage(),
    };
    const p = this.progress;
    try {
      const initial = await trial(source.config, this.cards, signal, undefined, source);
      for (let n = 0; n < generations; n++) {
        const number = series.rounds.length + 1;
        const startUsage = { ...p.usage };
        const { decks, versions } = lineage(source, series);
        p.message = "Generation " + number + " · Reviewing both decks";
        const swaps = await Promise.all(
          seats.map((seat) => {
            const prev = series.rounds.map((g) => g.seats[seat]);
            const last = prev.at(-1);
            return propose(
              decks[seat],
              last ? (last.adopted ? last.after : last.before) : initial.stats[seat],
              prev,
              this.cards,
              mode,
              signal,
              p.usage,
            );
          }),
        );
        const variants: Pair[] = [
          decks,
          [replace(decks[0], swaps[0]), decks[1]],
          [decks[0], replace(decks[1], swaps[1])],
        ];
        // Each challenger also faces its own parent with both seat assignments.
        for (const s of seats) {
          const proposal = variants[1 + s][s];
          variants.push([proposal, decks[s]], [decks[s], proposal]);
        }
        const games: Fixture[] = [];
        const records: Trial[][] = variants.map(() => []);
        for (let pair = 0; pair < pairs; pair++) {
          const seed = (source.config.seed + number * 1009 + pair) >>> 0;
          for (let variant = 0; variant < variants.length; variant++)
            for (const first of seats) {
              signal.throwIfAborted();
              p.message = `Generation ${number} · ${["Original decks", "P0 revision", "P1 revision", "P0 head-to-head", "P0 head-to-head", "P1 head-to-head", "P1 head-to-head"][variant]} · P${first} starts`;
              const config: JsGameConfig = {
                ...source.config,
                decks: variants[variant],
                seed,
                first_player: first,
              };
              const match = await trial(
                config,
                this.cards,
                signal,
                mode === "modelPlayer" ? [modelPlayer(p.usage), modelPlayer(p.usage)] : undefined,
              );
              const g = match.game;
              g.benchmark = source.id;
              records[variant].push(match);
              games.push({
                id: g.id,
                first,
                seed,
                variant,
                winner: g.winner,
                over: g.over,
                turns: g.turn,
                moves: g.steps.length,
              });
              p.done++;
            }
        }
        signal.throwIfAborted();
        const reviews = seats.map((seat) => {
          const control = score(games, seat, 0),
            candidate = score(games, seat, seat + 1);
          const duel = games.filter((g) => g.variant === 3 + 2 * seat || g.variant === 4 + 2 * seat);
          const headToHead = score(
            duel.map((g) => ({
              ...g,
              variant: 0,
              winner: g.winner == null ? null : g.winner === (g.variant % 2 === 1 ? 0 : 1) ? 0 : 1,
            })),
            0,
            0,
          );
          return {
            headToHead,
            parent: versions[seat],
            proposed: number,
            swap: swaps[seat],
            control,
            candidate,
            adopted: promote(control, candidate, headToHead),
            before: combine(records[0].map((m) => m.stats[seat])),
            after: combine(records[seat + 1].map((m) => m.stats[seat])),
          };
        });
        for (const t of records.flat()) this.history.persist(t.game);
        const delta = {
          requests: p.usage.requests - startUsage.requests,
          input: p.usage.input - startUsage.input,
          output: p.usage.output - startUsage.output,
        };
        series.rounds.push({ number, seats: reviews, games, usage: delta });
        if (!this.series.includes(series)) this.series.push(series);
        const file = join(this.dir, "series.json");
        writeFileSync(file + ".tmp", JSON.stringify(this.series), { mode: 0o600 });
        renameSync(file + ".tmp", file);
      }
      p.message = "Complete";
    } catch (error) {
      p.message = signal.aborted ? "Stopped · completed generations saved" : String(error);
      this.controller.abort();
    } finally {
      p.running = false;
    }
  }
}
