import { Match, type Action, type Event, type MatchConfig, type Observation } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import type { Agent, Card } from "./agents";
import { cardId } from "./cards";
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
const distance = (a: number, b: number) =>
  Math.abs((a % 5) - (b % 5)) + Math.abs(Math.floor(a / 5) - Math.floor(b / 5));

// A deterministic pilot for paired testing. Use only the acting seat's projection.
export function pilot(v: Observation, seat: number, cards: Cards) {
  const enemy = v.players[1 - seat].avatar_id;
  const goal = v.units.find((u) => u.id === enemy)?.location.sq ?? (seat ? 2 : 17);
  const siteCount = v.hand.filter((card) => cards.get(cardId(card))?.type === "Site").length;
  const score = (action: Action) => {
    switch (action.variant) {
      case "KeepHand":
        return 100;
      case "DrawChoice":
        return action.fields.deck.variant === (siteCount ? "Spellbook" : "Atlas") ? 10 : 0;
      case "AttackUnit":
        return action.fields.target_id === enemy ? 120 : 89;
      case "ChooseMoveAttack": {
        const { target } = action.fields;
        return !target ? 0 : target.variant === "Unit" ? (target.fields === enemy ? 120 : 95) : 80;
      }
      case "AttackSite":
        return 85;
      case "ShootRanged":
        return 83;
      case "Defend":
        return action.fields.units.length;
      case "AvatarPlaySite":
        return 75 - distance(action.fields.sq, goal);
      case "CastMinion": {
        const { hand_idx, sq } = action.fields;
        return 50 + (cards.get(cardId(v.hand[hand_idx]))?.attack ?? 0) - distance(sq, goal);
      }
      case "CastMagic": {
        const { target_unit, target_sq } = action.fields;
        const victims = v.units.filter((u) => u.id === target_unit || u.location.sq === target_sq);
        const gain = victims.reduce(
          (sum, u) => sum + (u.controller === seat ? -1 : 1) * (u.life != null ? 5 : 2),
          0,
        );
        return gain > 0 ? 66 + gain : -1;
      }
      case "MoveUnit":
        return 30 - distance(action.fields.dest.sq, goal);
      case "ActivateAbility":
        return action.fields.source_id === v.players[seat].avatar_id && !v.hand.length ? 45 : 0;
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
  observe(seat: number, v: Observation, index: number, events: Event[]) {
    const m = this.seats[seat];
    const stat = (id: number) => (m.cards[id] ??= { held: 0, playable: 0, played: 0 });
    const action = v.visible_choices[index];
    for (const e of events) {
      if (
        e.type === "value_delta" &&
        e.kind === "mana" &&
        e.delta < 0 &&
        "player" in e.target &&
        e.target.player === seat &&
        action.variant !== "EndTurn"
      )
        m.spent -= e.delta;
    }
    if (
      ["AttackUnit", "AttackSite", "ShootRanged"].includes(action.variant) ||
      (action.variant === "ChooseMoveAttack" && action.fields.target)
    )
      m.attacks++;
    if (!v.turn || v.active_player !== seat) return;
    const hand = v.hand.map(cardId);
    const inHand = (a: Action) =>
      "fields" in a && typeof a.fields === "object" && "hand_idx" in a.fields && a.fields.hand_idx != null
        ? hand[a.fields.hand_idx]
        : undefined;
    for (const id of hand) if (this.cards.get(id)?.type !== "Site") this.held[seat].add(id);
    for (const a of v.visible_choices) {
      const id = inHand(a);
      if (id != null && this.held[seat].has(id)) this.legal[seat].add(id);
    }
    const played = inHand(action);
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
  config: MatchConfig,
  cards: Cards,
  signal: AbortSignal,
  agents?: Agent[],
  replay?: RecordGame,
): Promise<Trial> {
  const session = new Match(config);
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
      const v = session.decision(seat)!.view;
      const { visible_choices: choices, ...view } = v;
      if (!choices.length) throw Error("No visible move at revision " + i);
      let index = saved && "Visible" in saved.choice ? saved.choice.Visible : undefined;
      if (index == null && agents && choices.length > 1 && !saved) {
        const ids = [
          ...view.hand,
          ...view.units.map((u) => u.card),
          ...view.sites.flatMap((s) => (s ? [s.card] : [])),
        ].map(cardId);
        index = await agents[seat].choose(
          {
            seat,
            view,
            choices,
            cards: Object.fromEntries(ids.map((id) => [id, cards.get(id)])),
            events: session.eventsSince(seat, Math.max(0, i - 10)).slice(-32),
          },
          signal,
        );
        signal.throwIfAborted();
      }
      index ??= pilot(v, seat, cards);
      if (!Number.isInteger(index) || !choices[index]) throw Error("Invalid action index");
      const choice = saved?.choice ?? { Visible: index };
      const receipt = session.submit(seat, { revision: session.revision, choice });
      game.steps.push({ viewer: seat, choice });
      review.observe(seat, v, index, receipt.events);
      if (i % 32 === 31) await Bun.sleep(0);
    }
    const final = session.observe("spectator");
    game.over = final.phase.variant === "Over";
    game.winner = final.winner;
    game.turn = final.turn;
    game.life = final.players.map((p) => final.units.find((u) => u.id === p.avatar_id)?.life ?? 0);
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
