import { decisionDetail, type DecisionView } from "./decisions";
import type { WasmSession, JsChoiceSource } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";

type Choice = { variant: string; fields?: Record<string, any>; detail?: string };

function visibleChoice(view: DecisionView & { visible_choices: Choice[]; hand: number[] }, index: number) {
  const { variant, fields } = view.visible_choices[index];
  return {
    variant,
    fields,
    card: fields?.hand_idx == null ? undefined : view.hand[fields.hand_idx],
    detail: decisionDetail(view, index, variant, fields ?? {}),
  };
}
type Decision = { viewer: number; choice: { Visible?: number }; revision: number; events: unknown[] };
type Step = Decision & { turn: number; action: Choice & { card?: number } };

// Group the same choices the seat can submit. A fork keeps inspector reads
// independent from the decision cached for an external player.
function options(session: WasmSession, seat: number) {
  const fork = session.forkForStudy();
  try {
    const { view } = JSON.parse(fork.decisionJson(seat)!);
    const choices = view.visible_choices.map((_: Choice, index: number) => visibleChoice(view, index));
    const sources: { source: JsChoiceSource; indices: number[] }[] = [];
    function add(source: JsChoiceSource) {
      const matches = JSON.parse(fork.choicesFrom(seat, source));
      const indices = matches.flatMap((c: { Visible?: number }) => (c.Visible == null ? [] : [c.Visible]));
      if (indices.length) sources.push({ source, indices });
    }
    add({ type: "prompt" });
    for (const deck of ["Atlas", "Spellbook"]) add({ type: "deck", deck });
    for (const index of view.hand.keys()) add({ type: "hand", index });
    for (const { id } of view.units) add({ type: "realm", entity: { unit: id } });
    for (const { id } of view.artifacts) add({ type: "realm", entity: { artifact: id } });
    for (const { id } of view.auras) add({ type: "realm", entity: { aura: id } });
    for (const [site, card] of view.sites.entries()) if (card) add({ type: "realm", entity: { site } });
    for (const [owner, p] of view.players.entries())
      for (const index of p.cemetery.keys()) add({ type: "cemetery", owner, index });
    for (const card of view.collection) add({ type: "collection", card });
    for (const index of view.stolen_spells.keys()) add({ type: "stolen", index });
    return { seat, choices, sources };
  } finally {
    fork.free();
  }
}

// The local inspector keeps every accepted reply, plus one independent
// position per 16 moves. Seeking replays at most 15 replies on a fresh fork.
const stride = 16;
export class Playback {
  private checkpoints = new Map<number, WasmSession>();
  private steps: Step[] = [];
  constructor(readonly id: string = crypto.randomUUID()) {}

  dispose() {
    for (const position of this.checkpoints.values()) position.free();
    this.checkpoints.clear();
  }

  submit(session: WasmSession, seat: number, choice: { Visible?: number }) {
    const revision = Number(session.revision());
    if (revision % stride === 0 && !this.checkpoints.has(revision)) {
      this.checkpoints.set(revision, session.forkForStudy());
    }
    const { view } = JSON.parse(session.decisionJson(seat) ?? "null") ?? {};
    if (!view) throw Error("No pending decision");
    // Do not publish the host receipt. Resolve only the visible action and
    // expose spectator-projected effects, never the complete hand.
    const index = choice.Visible;
    const action = index != null && view.visible_choices[index]
      ? visibleChoice(view, index)
      : { variant: Object.keys(choice)[0] };
    const result = JSON.parse(session.submitWithReceiptJson(seat, JSON.stringify(choice)));
    this.steps.push({
      revision: result.revision,
      viewer: seat,
      choice,
      turn: view.turn,
      action,
      events: result.events,
    });
  }

  private seek(revision: number) {
    const base = revision - (revision % stride);
    const position = this.checkpoints.get(base)!.forkForStudy();
    try {
      for (const step of this.steps.slice(base, revision)) {
        position.decisionJson(step.viewer);
        position.submitJson(step.viewer, JSON.stringify(step.choice));
      }
      return position;
    } catch (error) {
      position.free();
      throw error;
    }
  }

  read(session: WasmSession, params: URLSearchParams) {
    const latest = Number(session.revision());
    const revision = Number(params.get("revision") ?? latest);
    if (
      !Number.isSafeInteger(revision) ||
      revision < 0 ||
      revision > latest ||
      (params.has("match") && params.get("match") !== this.id)
    ) {
      return Response.json({ expired: true }, { status: 410 });
    }
    const position = revision === latest ? session : this.seek(revision);
    try {
      if (params.has("preview")) {
        const seat = Number(params.get("seat"));
        const index = Number(params.get("preview"));
        const fork = position.forkForStudy();
        try {
          if (!fork.decisionJson(seat)) throw Error("No decision");
          const { events } = JSON.parse(fork.submitWithReceiptJson(seat, JSON.stringify({ Visible: index })));
          return Response.json({ events, pending: Array.from(fork.pendingPlayers()) });
        } catch {
          return Response.json({ unavailable: true }, { status: 400 });
        } finally {
          fork.free();
        }
      }
      const pending = Array.from(position.pendingPlayers());
      const since = params.get("known") === this.id ? Number(params.get("since")) : 0;
      return Response.json({
        match: this.id,
        latest,
        revision,
        steps: this.steps.slice(since),
        view: JSON.parse(position.observeJson(255)),
        legalOptions: pending.map((seat) => options(position, seat)),
      });
    } finally {
      if (position !== session) position.free();
    }
  }
}
