import { actionName } from "./mechanics";
import type { Action, EngineTerm } from "./types";

/** Which player an effect is about. Other roles belong to neither side. */
const sides: Record<string, number | undefined> = {
  Controller: 1,
  Ally: 1,
  Opponent: -1,
  Enemy: -1,
};

interface AbilityContext {
  hook: string;
  text: string;
  binding: string;
  does: Action[];
}

interface HookedAction extends Action {
  hook: string;
}

/**
 * A symmetric effect treats both players alike. An asymmetric one favors or hurts one of them. An
 * effect on one chosen card is neither, and so is a cost.
 */
export function symmetryOf(
  action: Action,
  term: Pick<EngineTerm, "duration"> & { condition: string[] },
  ability: AbilityContext,
  cardActions: HookedAction[],
  hasMechanic: boolean,
): "symmetric" | "asymmetric" | null {
  const { verb, role } = action;
  // A strike names the unit that strikes. The damage says who is hit.
  if (verb === "Strike" || verb === "Attack") return null;
  // Every Avatar can play or draw a site.
  if (ability.binding === "avatar_site_action") return null;

  const side = sides[role];
  const sacrificesSite = ability.does.some(
    (other) => other.verb === "Sacrifice" && other.role === "Location",
  );
  if (side || role === "Location") {
    const paid = actionName(action) === "Change Site" && sacrificesSite ? "Sacrifice" : verb;
    if (isCost(paid, ability.text)) return null;
  }

  if (side) {
    if (hasOpposite(action, side, ability.hook, cardActions)) return "symmetric";
    return hasMechanic ? "asymmetric" : null;
  }
  switch (role) {
    case "Each":
      return verb === "Control" && /\b(you|gain) control\b/i.test(ability.text)
        ? "asymmetric"
        : "symmetric";
    case "Any":
      return concernsOnePlayer(term, ability) ? null : "symmetric";
    case "Location":
      return siteSymmetry(action, ability.text, sacrificesSite);
    default:
      return null;
  }
}

/** Whether the same ability does the same thing to the other player. */
function hasOpposite(action: Action, side: number, hook: string, cardActions: HookedAction[]) {
  // Casting for free is part of the cast, which the other player may get too.
  const anyCast = /^Cast./.test(action.resource ?? "");
  return cardActions.some((other) => {
    if (other.hook !== hook || sides[other.role] !== -side) return false;
    return anyCast
      ? other.verb === "Cast"
      : other.verb === action.verb && other.resource === action.resource;
  });
}

/** The player picks one person once, a bearer gains from it, or it is about a single site. */
function concernsOnePlayer(
  term: Pick<EngineTerm, "duration"> & { condition: string[] },
  { hook, text }: AbilityContext,
): boolean {
  const once =
    ["Instant", "Turn"].includes(term.duration) && ["Genesis", "Cast", "Deathrite"].includes(hook);
  const siteController = term.condition.some((condition) =>
    /\bsite('s)? controller\b|\bcontroller of source's site\b/.test(condition),
  );
  const thisSite = /\bto this site\b/i.test(text) && !/\banyone\b/i.test(text);
  return once || siteController || thisSite || /\bbearer\b/i.test(text);
}

/** A place belongs to nobody, so the printed words say whose sites an effect is about. */
function siteSymmetry(action: Action, text: string, sacrificesSite: boolean) {
  if (action.verb === "Play" || sacrificesSite) return "asymmetric";
  const name = actionName(action);
  const rules = text.replace(
    /\b(until|at the (start|end) of|on|during) your( next)? turn\b|\bstarting at your back row\b/gi,
    "",
  );
  const namesOneSide = /\byour\b|\b(you|gain) control\b|\b(allied|enemy) sites?\b/i.test(rules);
  if (namesOneSide || (name === "Give Site" && /\byou (may|can)\b/i.test(rules))) {
    return "asymmetric";
  }
  if (name.startsWith("Stop")) return "symmetric";
  const wholeRealm =
    /\bsites\b(?! it\b)|\beverything\b|\bplayers\b|\banyone\b|\b(the|entire) realm\b/i.test(rules);
  const chosenSite = /\b(target|single|two)\b[^.]*\bsites?\b/i.test(rules);
  return wholeRealm && !chosenSite ? "symmetric" : null;
}

/** How the rules text words each kind of payment. */
const paymentWords: Record<string, string | undefined> = {
  Sacrifice: "sacrific",
  Discard: "discard",
  Banish: "banish",
  Tap: "\\btap\\b",
  Reveal: "reveal",
  Take: "\\bbreak",
  Lower: "\\blife\\b",
};

/** Words that start a place, as in "banish it to the cemetery", and not a purpose. */
const placeWords =
  "(?:an?|the|your|its|their|his|her|each|every|any|all|that|this|target|another|" +
  "hand|there|here|you|it|them|units?|minions?|sites?|players?)\\b";

/** What a player gives up to use a card: words before the arrow, or giving up one thing to do another. */
function isCost(verb: string, text: string): boolean {
  const word = paymentWords[verb];
  if (!word) return false;
  const beforeArrow = RegExp(word + ".*→", "i");
  const doneToGain = RegExp(`\\bby ${word}|${word}[^.→]*? to (?!${placeWords})[a-z]`, "i");
  const mentioned = RegExp(word, "i");
  return text
    .split(/(?<=\.)\s+/)
    .some(
      (sentence) =>
        beforeArrow.test(sentence) ||
        doneToGain.test(sentence) ||
        (mentioned.test(sentence) &&
          /\b(additional cost|rather than pay|less to cast)\b/i.test(sentence)),
    );
}
