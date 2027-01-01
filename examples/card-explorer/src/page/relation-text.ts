import { offeredRelations, related, relatedCards } from "./catalogue";

/* Words for the related cards, shared by the card dialog and the results. */

const relationNames: Record<string, string> = {
  with: "Played with",
  counters: "Counters",
  similar: "Similar rules",
  purpose: "Same job",
};

export const relationTabs = Object.entries(relationNames)
  .filter(([field]) => offeredRelations.includes(field))
  .map(([field, label]) => ({ field, label }));

export const relationHelp: Record<string, string> = {
  with: "Cards players run alongside this one more often than comparable lists do. Popular together does not mean strong.",
  counters:
    "From test games in which the engine played every card against this one. Cards that stop what it does come first, then clean removal, then cards that need a set-up or only slow it down. Popular cards lead each group.",
  similar: "Shared engine effects and mechanics. Targets, timing and direction can differ.",
  purpose:
    "Cards that do the same things, closest in cost and size first. Compares what each card does in the engine.",
};

export const answerHelp = (name: string) =>
  [relatedCards.limitOnAnswers(name), relationHelp.counters].filter(Boolean).join(" ");

/** Explains a card with no partners. Cards in few lists are counted but not compared. */
export function noPartnersText(name: string): string {
  const [players = 0, ...partners] = related.with?.[related.names.indexOf(name)] ?? [];
  if (partners.length) return "";
  const advice = "Try Similar rules or Same job.";
  if (!players) return `No public Constructed list in the archive uses ${name}. ${advice}`;
  const have = players === 1 ? "player has" : "players have";
  const why = players < 12 ? ", too few to compare." : ", and no card stands out.";
  return `Only ${players} ${have} a public Constructed list with ${name}${why} ${advice}`;
}
