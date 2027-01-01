import type { Card, RandomSelection } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import { cardId, cardsById } from "./cards";

function card(ref: Card) {
  const id = cardId(ref);
  return cardsById().get(id)?.name ?? "Card #" + id;
}

type Piece = { id: number; card: Card };
export type DecisionView = {
  units: Piece[];
  artifacts: Piece[];
  damage_redirect?: { amount: number; recipient: number };
  random?: { source: Card; options: { selection: RandomSelection }[] };
};

// Look up the meaning of the offered index before submitting it. A hit may
// remove its own source, and a random outcome number is local to its prompt.
export function decisionDetail(view: DecisionView, index: number, variant: string, f: Record<string, any>) {
  const piece = (items: Piece[], id: number, fallback: string) => {
    const item = items.find((p) => p.id === id);
    return (item ? card(item.card) : fallback) + " #" + id;
  };
  const unit = (id: number) => piece(view.units, id, "Unit");
  const artifact = (id: number) => piece(view.artifacts, id, "Artifact");
  switch (variant) {
    case "ChooseDamageRedirect": {
      const hit = view.damage_redirect;
      const amount = hit && hit.recipient === f.from ? hit.amount + " damage" : "damage";
      if (!f.choice) return "Keep " + amount + " on " + unit(f.from);
      const target = f.choice.Printed ?? f.choice.Granted;
      if (!target) return;
      const grant = target.caster == null ? "" : " (granted by P" + target.caster + ")";
      return amount + " from " + unit(f.from) + " → " + unit(target.unit_id) + grant;
    }
    case "ChooseDamageModifier": {
      const m = f.modifier;
      const source = m.Unit ? unit(m.Unit.unit_id)
        : m.Artifact ? artifact(m.Artifact.artifact_id)
        : m.Area ? card(m.Area.card) + " @" + m.Area.entered_at
        : m.CriticalStrike ? "Critical Strike #" + (m.CriticalStrike.copy + 1) : undefined;
      if (source) return source + " → " + unit(f.unit_id);
      break;
    }
    case "ChooseDamagePrevention": {
      const e = f.effect;
      const effect = e.ReturnArtifact ? "Return " + artifact(e.ReturnArtifact.artifact_id)
        : e.Spend === "Bearer" ? "Spend equipment prevention"
        : e.Spend === "Printed" ? "Spend printed prevention" : e;
      if (typeof effect === "string") return effect + " · " + unit(f.unit_id);
      break;
    }
    case "ChooseRandomOutcome":
    case "ChooseRandomDiscardKind": {
      // The engine projects these in visible choice order. Never consult
      // either player's hand to identify a blind selection.
      const random = view.random;
      const s: Record<string, any> | undefined = random?.options[index]?.selection;
      if (!random || !s) return;
      const prefix = card(random.source) + " · ";
      if (s.DieFace) return prefix + s.DieFace.face + " on d" + s.DieFace.sides;
      if (s.Unit) return prefix + unit(s.Unit.id);
      if (s.Artifact) return prefix + artifact(s.Artifact.id);
      if (s.Spell) return prefix + card(s.Spell.card);
      if (s.Cemetery) return prefix + card(s.Cemetery.card) + " · P" + s.Cemetery.owner + " cemetery #" + (s.Cemetery.index + 1);
      if (s.Mutation) return prefix + s.Mutation.mutation;
      if (s.DiscardKind) return prefix + (s.DiscardKind.site ? "Site" : "Spell");
      if (s.BlindSpell) return prefix + "Hidden spell #" + (s.BlindSpell.ordinal + 1);
      const slot = s.OwnSpell ?? s.OwnDiscard;
      if (slot) return prefix + "Hand #" + (slot.hand_idx + 1);
      const square = s.Square ?? s.Site;
      if (square) return prefix + "ABCDE"[square.sq % 5] + (Math.floor(square.sq / 5) + 1);
    }
  }
}
