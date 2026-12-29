import { WasmSession, type JsGameConfig } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import type { Agent, Card } from "./agents";
import type { RecordGame } from "./history";

export type Cards = Map<number, Card>;
export type CardStats = { held: number; playable: number; played: number };
export type Metrics = {
  turns: number;
  spent: number;
  unused: number;
  attacks: number;
  cards: Record<number, CardStats>;
};
export const metrics = (): Metrics => ({ turns: 0, spent: 0, unused: 0, attacks: 0, cards: {} });
type Unit = { id: number; controller: number; card: number; life: number | null; location: { sq: number } };
type Action = { variant: string; fields?: Record<string, any> };
type Position = {
  active_player: number;
  turn: number;
  hand: number[];
  units: Unit[];
  sites: ({ card: number } | null)[];
  players: { mana: number; avatar_id: number }[];
  visible_choices: Action[];
};
const distance = (a: number, b: number) =>
  Math.abs((a % 5) - (b % 5)) + Math.abs(Math.floor(a / 5) - Math.floor(b / 5));

// A deterministic pilot for paired testing. Use only the acting seat's projection.
export function pilot(v: Position, seat: number, cards: Cards) {
  const enemy = v.players[1 - seat].avatar_id;
  const target = v.units.find((u) => u.id === enemy)?.location.sq ?? (seat ? 2 : 17);
  const siteCount = v.hand.filter((id) => cards.get(id)?.type === "Site").length;
  const score = ({ variant, fields: f = {} }: Action) => {
    const c = cards.get(v.hand[f.hand_idx]);
    switch (variant) {
      case "KeepHand":
        return 100;
      case "DrawChoice":
        return f.deck.variant === (siteCount ? "Spellbook" : "Atlas") ? 10 : 0;
      case "AttackUnit":
        return f.target_id === enemy ? 120 : 89;
      case "ChooseMoveAttack":
        return !f.target ? 0 : f.target.variant === "Unit" ? (f.target.fields === enemy ? 120 : 95) : 80;
      case "AttackSite":
        return 85;
      case "ShootRanged":
        return 83;
      case "Defend":
        return BigInt(f.units).toString(2).replaceAll("0", "").length;
      case "AvatarPlaySite":
        return 75 - distance(f.sq, target);
      case "CastMinion":
        return 50 + (c?.attack ?? 0) - distance(f.sq, target);
      case "CastMagic": {
        const victims = v.units.filter((u) => u.id === f.target_unit || u.location.sq === f.target_sq);
        const gain = victims.reduce(
          (sum, u) => sum + (u.controller === seat ? -1 : 1) * (u.life != null ? 5 : 2),
          0,
        );
        return gain > 0 ? 66 + gain : -1;
      }
      case "MoveUnit":
        return 30 - distance(f.dest.sq, target);
      case "ActivateAbility":
        return f.source_id === v.players[seat].avatar_id && !v.hand.length ? 45 : 0;
      case "AvatarDrawSite":
        return siteCount ? 0 : 15;
      case "EndTurn":
        return 1;
      default:
        return 0;
    }
  };
  let index = 0,
    best = -Infinity;
  for (const [i, a] of v.visible_choices.entries()) {
    const value = score(a);
    if (value > best) {
      best = value;
      index = i;
    }
  }
  return index;
}

// Count one opportunity per card name per own turn, even if several prompts
// offered it. A held card with no legal play is a proxy for a dead draw.
export class Review {
  readonly seats = [metrics(), metrics()];
  private held = [new Set<number>(), new Set<number>()];
  private legal = [new Set<number>(), new Set<number>()];
  constructor(private cards: Cards) {}
  observe(seat: number, v: Position, index: number, events: any[]) {
    const m = this.seats[seat];
    const stat = (id: number) => (m.cards[id] ??= { held: 0, playable: 0, played: 0 });
    const action = v.visible_choices[index];
    for (const e of events) {
      if (
        e.type === "value_delta" &&
        e.kind === "mana" &&
        e.delta < 0 &&
        e.target.player === seat &&
        action.variant !== "EndTurn"
      )
        m.spent -= e.delta;
    }
    if (
      ["AttackUnit", "AttackSite", "ShootRanged"].includes(action.variant) ||
      (action.variant === "ChooseMoveAttack" && action.fields?.target)
    )
      m.attacks++;
    if (!v.turn || v.active_player !== seat) return;
    for (const id of v.hand) if (this.cards.get(id)?.type !== "Site") this.held[seat].add(id);
    for (const a of v.visible_choices) {
      const id = v.hand[a.fields?.hand_idx];
      if (id != null && this.held[seat].has(id)) this.legal[seat].add(id);
    }
    const played = v.hand[action.fields?.hand_idx];
    if (played != null && action.variant.startsWith("Cast")) stat(played).played++;
    if (action.variant === "EndTurn") {
      m.turns++;
      m.unused += v.players[seat].mana;
      for (const id of this.held[seat]) stat(id).held++;
      for (const id of this.legal[seat]) stat(id).playable++;
      this.held[seat].clear();
      this.legal[seat].clear();
    }
  }
}

export type Trial = { game: RecordGame; stats: Metrics[] };
export async function trial(
  config: JsGameConfig,
  cards: Cards,
  signal: AbortSignal,
  agents?: Agent[],
  replay?: RecordGame,
): Promise<Trial> {
  const session = new WasmSession(config);
  const review = new Review(cards);
  const game: RecordGame = {
    id: crypto.randomUUID(),
    config,
    steps: [],
    players: agents?.map((a) => a.name) ?? ["Local", "Local"],
    started: Date.now(),
    turn: 0,
    winner: null,
    over: false,
    life: [],
  };
  try {
    for (let i = 0; i < (replay?.steps.length ?? 320); i++) {
      signal.throwIfAborted();
      const saved = replay?.steps[i];
      const seat = saved?.viewer ?? session.pendingPlayers()[0];
      if (seat == null) break;
      const v: Position = JSON.parse(session.decisionJson(seat)!).view;
      const { visible_choices: choices, ...view } = v;
      if (!choices.length) throw Error("No visible move at revision " + i);
      let index = saved?.choice.Visible;
      if (index == null && agents && choices.length > 1 && !saved) {
        const ids = [
          ...view.hand,
          ...view.units.map((u) => u.card),
          ...view.sites.flatMap((s) => (s ? [s.card] : [])),
        ];
        index = await agents[seat].choose(
          {
            seat,
            view,
            choices,
            cards: Object.fromEntries(ids.map((id) => [id, cards.get(id)])),
            events: JSON.parse(session.eventsSinceJson(seat, BigInt(Math.max(0, i - 10)))).slice(-32),
          },
          signal,
        );
        signal.throwIfAborted();
      }
      index ??= pilot(v, seat, cards);
      if (!Number.isInteger(index) || !choices[index]) throw Error("Invalid action index");
      const choice = saved?.choice ?? { Visible: index };
      const receipt = JSON.parse(session.submitWithReceiptJson(seat, JSON.stringify(choice)));
      game.steps.push({ viewer: seat, choice });
      review.observe(seat, v, index, receipt.events);
      if (i % 32 === 31) await Bun.sleep(0);
    }
    const final = JSON.parse(session.observeJson(255));
    game.over = final.phase.variant === "Over";
    game.winner = final.winner;
    game.turn = final.turn;
    game.life = final.players.map(
      (p: { avatar_id: number }) => final.units.find((u: Unit) => u.id === p.avatar_id)?.life ?? 0,
    );
    return { game, stats: review.seats };
  } finally {
    session.free();
  }
}

export function combine(items: Metrics[]) {
  const sum = metrics();
  for (const m of items) {
    for (const k of ["spent", "unused", "attacks", "turns"] as const) sum[k] += m[k];
    for (const [id, c] of Object.entries(m.cards)) {
      const r = (sum.cards[Number(id)] ??= { held: 0, playable: 0, played: 0 });
      r.held += c.held;
      r.playable += c.playable;
      r.played += c.played;
    }
  }
  return sum;
}
