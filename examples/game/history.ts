import { mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { WasmSession, type JsGameConfig } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import { cardId } from "./cards";
import { Playback } from "./playback";

type Move = { viewer: number; choice: { Visible?: number } };
export type RecordGame = {
  benchmark?: string;
  id: string;
  config: JsGameConfig;
  players: string[];
  started: number;
  steps: Move[];
  over: boolean;
  winner: number | null;
  turn: number;
  life: number[];
};

export function rebuild(game: RecordGame) {
  const session = new WasmSession(game.config);
  const playback = new Playback(game.id);
  try {
    for (const { viewer, choice } of game.steps) playback.submit(session, viewer, choice);
    return { session, playback };
  } catch (error) {
    playback.dispose();
    session.free();
    throw error;
  }
}

export class History {
  private games = new Map<string, RecordGame>();
  constructor(private directory: string) {
    mkdirSync(directory, { recursive: true, mode: 0o700 });
    for (const file of readdirSync(directory).filter((s) => s.endsWith(".json"))) {
      const game: RecordGame = JSON.parse(readFileSync(join(directory, file), "utf8"));
      this.games.set(game.id, game);
    }
  }
  get(id: string) {
    return this.games.get(id);
  }
  latest() {
    return this.all()[0];
  }
  all() {
    return [...this.games.values()].filter((g) => !g.benchmark).sort((a, b) => b.started - a.started);
  }
  save(game: RecordGame, session: WasmSession) {
    const view = JSON.parse(session.observeJson(255));
    game.over = view.phase.variant === "Over";
    game.winner = view.winner;
    game.turn = view.turn;
    game.life = view.players.map(
      (p: { avatar_id: number }) => view.units.find((u: { id: number }) => u.id === p.avatar_id)?.life ?? 0,
    );
    this.persist(game);
  }
  persist(game: RecordGame) {
    const file = join(this.directory, game.id + ".json");
    writeFileSync(file + ".tmp", JSON.stringify(game), { mode: 0o600 });
    renameSync(file + ".tmp", file);
    this.games.set(game.id, game);
  }
  summaries(names: Record<number, { name: string }>) {
    return this.all().map(({ config, steps, ...game }) => ({
      ...game,
      moves: steps.length,
      avatars: config.decks.map((deck) => names[cardId(deck.avatar)]?.name ?? "Avatar"),
    }));
  }
}
