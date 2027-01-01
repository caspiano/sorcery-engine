import type { Ability, Card, Row } from "../data/types";
import type { RelatedCard } from "./types";

/*
 * Finds cards that could fill the same slot in a deck: they do the same things, at a similar cost and
 * size. It compares what the page already knows about each card, so a new card needs no tags.
 */

/** One thing a card does, in words that still fit when another card shares it. */
interface Fact {
  what: string;
  /** The kind of card it does this to, for answers such as "removes minions". */
  kind?: string;
}

interface Profile {
  card: Card;
  facts: Map<string, Fact>;
  /** How much each fact says about the card. Rarer ones say more. */
  weights: Map<string, number>;
  totalWeight: number;
  /** It has rules that no fact covers, so a match says less. */
  hasUnknownRules: boolean;
  unknownWeight: number;
}

export function createSameJob(rows: Row[]) {
  let profiles: Map<string, Profile> | undefined;

  return (name: string): Map<string, RelatedCard> => {
    profiles ??= new Map(buildProfiles(rows).map((profile) => [profile.card.name, profile]));
    const wanted = profiles.get(name)!;
    const matches = [...profiles.values()]
      .filter((other) => other !== wanted && slotOf(other.card) === slotOf(wanted.card))
      .filter((other) => !isToken(other.card))
      .map((other) => ({ other, ...compareProfiles(wanted, other) }))
      .filter((match) => match.score > 0)
      .sort((a, b) => b.score - a.score);
    return new Map(
      matches
        .slice(0, 40)
        // Stop where the match gets weak instead of padding the list.
        .filter((match) => match.score >= matches[0].score / 4)
        .map(({ other, score, shared }) => [
          other.card.name,
          { score, reason: reasonFor(wanted, other.card, shared) },
        ]),
    );
  };
}

/** Avatars, sites and spells come from different parts of a deck and cannot replace each other. */
const slotOf = ({ type }: Card) => (type === "Avatar" || type === "Site" ? type : "Spell");

const isToken = ({ token, type, cost }: Card) =>
  token || (["Minion", "Artifact"].includes(type) && cost == null);

const hasSize = ({ type, defence }: Card) => type !== "Avatar" && defence != null;
const sizeOf = ({ attack, defence }: Card) => (attack! + defence!) / 2;

function buildProfiles(rows: Row[]): Profile[] {
  const profiles = rows.map((row): Profile => ({
    card: row.card,
    ...readFacts(row),
    weights: new Map(),
    totalWeight: 0,
    unknownWeight: 0,
  }));
  for (const slot of ["Avatar", "Site", "Spell"]) {
    weighFacts(profiles.filter((profile) => slotOf(profile.card) === slot));
  }
  return profiles;
}

function weighFacts(group: Profile[]) {
  const counts = new Map<string, number>();
  for (const { facts } of group) {
    for (const key of facts.keys()) counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  for (const profile of group) {
    for (const key of profile.facts.keys()) {
      const count = counts.get(key)!;
      // Something most of the group does, such as an avatar playing a site, says nothing.
      if (count * 2 > group.length) continue;
      const weight = Math.log(1 + group.length / count);
      profile.weights.set(key, weight);
      profile.totalWeight += weight;
    }
    if (profile.hasUnknownRules) profile.unknownWeight = Math.log(1 + group.length);
  }
}

function readFacts({ card, abilities, seen }: Row) {
  const facts = new Map<string, Fact>();

  const groups = [...abilities, ...seen.map((group) => ({ ...group, hook: "" }))];
  for (const { hook, terms } of groups) {
    for (const { does, to } of terms) {
      for (const what of does) {
        if (isMeans(what, to[0])) continue;
        // The Spellcaster keyword already says the card casts spells.
        if (what === "casts spells" && card.keywords.spellcaster) continue;
        facts.set(what, { what });
        facts.set(`${what} to ${sideOf(to[0])}`, { what });
        if (hook) facts.set(`${what} ${timingOf(hook)}`, { what });
      }
    }
  }
  for (const { act, kind, how } of answersOf(card, abilities)) {
    facts.set(`${act} ${kind}`, { what: act, kind });
    facts.set(`${act} ${kind} ${how}`, { what: `${act} ${how}`, kind });
  }
  const hasEffects = facts.size > 0;

  const keywords = Object.keys(card.keywords).filter((name) => !/Count$|Element$/.test(name));
  for (const name of keywords) {
    const printed = name[0].toUpperCase() + name.slice(1).replaceAll("_", " ");
    facts.set("has " + name, { what: "has " + printed });
  }
  if (card.type === "Site") {
    for (const element of card.elements) {
      facts.set("provides " + element, { what: "provides " + element });
    }
    if (card.elements.length > 1) {
      facts.set("provides several", { what: "provides several elements" });
    }
  }

  const rulesBeyondKeywords = keywords.reduce(
    (text, name) => text.replace(new RegExp(name.replaceAll("_", " "), "gi"), ""),
    card.text,
  );
  const hasUnknownRules = !hasEffects && /\p{L}{3}/u.test(rulesBeyondKeywords);
  return { facts, hasUnknownRules };
}

/** How a card works is not its job: a drawback, sacrificing itself as payment, or a bearer holding the ability. */
const isMeans = (what: string, to: string) =>
  what === "restricts itself" ||
  (what === "sacrifices" && to === "itself") ||
  (what === "gives abilities" && to !== "itself");

/** A chosen card is usually an enemy. */
function sideOf(to: string): string {
  if (["chosen card", "enemies"].includes(to)) return "theirs";
  if (["allies", "bearer", "host"].includes(to)) return "ours";
  return to;
}

/** There are many names for every turn. */
function timingOf(hook: string): string {
  if (/^(Cast|Genesis|Summon|Enter|Play)$/.test(hook)) return "once";
  if (hook === "Deathrite") return "on death";
  return hook === "Static" ? "always" : "repeatedly";
}

const answerableKinds = ["minion", "artifact", "aura", "site"];
const removingVerbs = ["Kill", "Destroy", "Banish", "Control", "Transform"];
const harmfulVerbs = [
  ...removingVerbs,
  "Damage",
  "Strike",
  "Return",
  "Disable",
  "Silence",
  "Tap",
  "Change",
  "Stop",
];
const ownRoles = ["Source", "Controller", "Ally", "Bearer", "Owner"];

/**
 * The test games say which kinds of card it answers. The compiler says whether it chooses a target,
 * shoots or does neither.
 */
function answersOf(card: Card, abilities: Ability[]) {
  const harmful = abilities.flatMap((ability) =>
    ability.does
      .filter(({ verb, role }) => harmfulVerbs.includes(verb) && !ownRoles.includes(role))
      .map((action) => ({ ...action, scope: ability.terms[action.step].scope })),
  );
  const methods = new Set(
    harmful.map(({ targeted, scope }) =>
      targeted ? "target" : scope === "AlongPath" ? "shot" : "area",
    ),
  );
  if (!methods.size) methods.add("area");

  const onlyDamages =
    harmful.some(({ verb }) => verb === "Damage") &&
    !harmful.some(({ verb }) => removingVerbs.includes(verb));
  const has = (kinds: string[], kind: string) => kinds.some((name) => name.toLowerCase() === kind);

  return answerableKinds
    .filter((kind) => has(card.hits, kind))
    .flatMap((kind) => {
      let act = "removes";
      if (!has(card.removes, kind)) act = "slows";
      else if (onlyDamages && kind === "minion") act = "damages";
      return [...methods].map((how) => ({ act, kind, how }));
    });
}

function compareProfiles(wanted: Profile, other: Profile) {
  const shared = [...other.weights.keys()].filter((key) => wanted.weights.has(key));
  const sharedWeight = shared.reduce((total, key) => total + wanted.weights.get(key)!, 0);
  // Any minion can stand in for another by size alone, but only just.
  const size = hasSize(wanted.card) && hasSize(other.card) ? 1 : 0;

  // Missing something this card does counts fully. Doing something extra counts for a third.
  const extraWeight = other.totalWeight + other.unknownWeight - sharedWeight;
  const possible = size + wanted.totalWeight + extraWeight / 3;
  let score = possible ? (sharedWeight + size) / possible : 0;
  score *= 0.5 + 0.5 * closeness(wanted.card.cost, other.card.cost, 0.3);
  if (size) score *= 0.6 + 0.4 * closeness(sizeOf(wanted.card), sizeOf(other.card), 0.25);
  if (other.card.type !== wanted.card.type) score *= 0.7;
  if (other.card.elements.some((name) => wanted.card.elements.includes(name))) score *= 1.05;
  return { score, shared };
}

/** 1 for equal numbers, and less the further apart they are. */
const closeness = (a: number | null, b: number | null, step: number) =>
  a == null || b == null ? 1 : 1 / (1 + step * Math.abs(a - b));

function reasonFor(wanted: Profile, card: Card, shared: string[]): string {
  /** What both do, most telling first, with the kinds of card they do it to. */
  const kindsByAct = new Map<string, string[]>();
  for (const key of shared.sort((a, b) => wanted.weights.get(b)! - wanted.weights.get(a)!)) {
    const { what, kind } = wanted.facts.get(key)!;
    if (!kindsByAct.has(what)) kindsByAct.set(what, []);
    if (kind) kindsByAct.get(what)!.push(kind);
  }
  const phrases = [...kindsByAct]
    // "removes a target minion" already says "removes minions".
    .filter(
      ([what, kinds]) =>
        !kinds.length ||
        what.includes(" ") ||
        !["target", "shot", "area"].some((how) => kindsByAct.has(`${what} ${how}`)),
    )
    .map(([what, kinds]) => phraseFor(what, kinds));

  const both = phrases.length ? "Also " + phrases.slice(0, 2).join(", ") : "Similar size";
  return [both, costDifference(wanted.card.cost, card.cost)].filter(Boolean).join(". ");
}

function phraseFor(what: string, kinds: string[]): string {
  if (!kinds.length) return what;
  const [act, how] = what.split(" ");
  const named = answerableKinds.filter((kind) => kinds.includes(kind));
  if (how === "target") return `${act} a target ${named.join(" or ")}`;
  const plural = `${act} ${named.map((kind) => kind + "s").join(" or ")}`;
  if (how === "shot") return `${plural} it shoots`;
  return how === "area" ? `${plural} without targeting` : plural;
}

function costDifference(wanted: number | null, other: number | null): string {
  if (wanted == null || other == null) return "";
  const difference = other - wanted;
  if (!difference) return "Same cost";
  return `${Math.abs(difference)} mana ${difference < 0 ? "cheaper" : "more"}`;
}
