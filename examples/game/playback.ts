import { decisionDetail } from "./decisions";
import type { Choice, ChoiceSource, Event, Match, Observation, Player } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";

type Label = { variant: string; fields?: Record<string, any>; detail?: string };

function visibleChoice(view: Observation, index: number) {
  const { variant, fields }: Label = view.visible_choices[index];
  return {
    variant,
    fields,
    card: fields?.hand_idx == null ? undefined : view.hand[fields.hand_idx],
    detail: decisionDetail(view, index, variant, fields ?? {}),
  };
}
type Step = {
  viewer: Player;
  choice: Choice;
  revision: number;
  events: Event[];
  turn: number;
  action: Label & { card?: unknown };
};
const visibleIndex = (choice: Choice) => ("Visible" in choice ? choice.Visible : undefined);

// Group the same choices the seat can submit.
function options(session: Match, seat: Player) {
  const { view } = session.decision(seat)!;
  const choices = view.visible_choices.map((_, index) => visibleChoice(view, index));
  const sources: { source: ChoiceSource; indices: number[] }[] = [];
  function add(source: ChoiceSource) {
    const indices = session.choicesFrom(seat, source).flatMap((choice) => visibleIndex(choice) ?? []);
    if (indices.length) sources.push({ source, indices });
  }
  add({ type: "prompt" });
  for (const variant of ["Atlas", "Spellbook"] as const) add({ type: "deck", deck: { variant } });
  for (const index of view.hand.keys()) add({ type: "hand", index });
  for (const { id } of view.units) add({ type: "realm", entity: { unit: id } });
  for (const { id } of view.artifacts) add({ type: "realm", entity: { artifact: id } });
  for (const { id } of view.auras) add({ type: "realm", entity: { aura: id } });
  for (const [site, card] of view.sites.entries()) if (card) add({ type: "realm", entity: { site } });
  for (const owner of [0, 1] as const)
    for (const index of view.players[owner].cemetery.keys()) add({ type: "cemetery", owner, index });
  for (const card of view.collection) add({ type: "collection", card });
  for (const index of view.stolen_spells.keys()) add({ type: "stolen", index });
  return { seat, choices, sources };
}

// The local inspector keeps every accepted reply, plus one independent
// position per 16 moves. Seeking replays at most 15 replies on a fresh fork.
const stride = 16;
export class Playback {
  private checkpoints = new Map<number, Match>();
  private steps: Step[] = [];
  constructor(readonly id: string = crypto.randomUUID()) {}

  dispose() {
    for (const position of this.checkpoints.values()) position.free();
    this.checkpoints.clear();
  }

  submit(session: Match, seat: Player, choice: Choice) {
    const { revision } = session;
    if (revision % stride === 0 && !this.checkpoints.has(revision)) {
      this.checkpoints.set(revision, session.forkForStudy());
    }
    const view = session.decision(seat)?.view;
    if (!view) throw Error("No pending decision");
    // Do not publish the host receipt. Resolve only the visible action and
    // expose spectator-projected effects, never the complete hand.
    const index = visibleIndex(choice);
    const action = index != null && view.visible_choices[index]
      ? visibleChoice(view, index)
      : { variant: Object.keys(choice)[0] };
    const result = session.submit(seat, { revision, choice });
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
        position.submit(step.viewer, { revision: position.revision, choice: step.choice });
      }
      return position;
    } catch (error) {
      position.free();
      throw error;
    }
  }

  read(session: Match, params: URLSearchParams) {
    const latest = session.revision;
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
        const seat = Number(params.get("seat")) as Player;
        const index = Number(params.get("preview"));
        const fork = position.forkForStudy();
        try {
          const { events } = fork.submit(seat, { revision, choice: { Visible: index } });
          return Response.json({ events, pending: fork.pendingPlayers() });
        } catch {
          return Response.json({ unavailable: true }, { status: 400 });
        } finally {
          fork.free();
        }
      }
      const pending = position.pendingPlayers();
      const since = params.get("known") === this.id ? Number(params.get("since")) : 0;
      return Response.json({
        match: this.id,
        latest,
        revision,
        steps: this.steps.slice(since),
        view: position.observe("spectator"),
        legalOptions: pending.map((seat) => options(position, seat)),
      });
    } finally {
      if (position !== session) position.free();
    }
  }
}
