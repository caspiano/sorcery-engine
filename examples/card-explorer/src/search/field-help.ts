/* What each field means, for the suggestions and the sidebar. */

export interface FieldHelp {
  text: string;
  /** Terms to try. Two of them work together. */
  examples?: string[];
  /** The sidebar names the field, and its name there already says this. */
  isInName?: boolean;
}

export const fieldHelp: Record<string, FieldHelp> = {
  interacts: { text: "Gives, breaks, needs or has it", examples: ["interacts:ward"] },
  does: { text: "What the card does", isInName: true, examples: ["does:draws", "to:opponent"] },
  to: {
    text: "Who the effect applies to",
    isInName: true,
    examples: ["does:draws", "to:opponent"],
  },
  symmetry: {
    text: "Same for both players, or better for one",
    examples: ["does:destroys", "symmetry:symmetric"],
  },
  hits: { text: "What it can remove, damage or stop" },
  removes: { text: "What it can remove. Silence, disable and tap do not count" },
  counters: { text: "What answers a card or Avatar", examples: ['counters:"stops Cherubim"'] },
  with: { text: "Played with a card in public decks" },
  similar: { text: "Rules like those of a card" },
  purpose: { text: "Does the same job as a card" },
  keyword: { text: "Keywords that the card has", isInName: true },
  element: { text: "Select two for cards with both", examples: ["element:water", "element:fire"] },
  elements: { text: "How many elements the card has", isInName: true, examples: ["elements>=2"] },
  type: { text: "Card type", isInName: true },
  subtype: { text: "Minion type or other subtype", isInName: true },
  cost: { text: "Mana cost", isInName: true, examples: ["cost<=3"] },
  power: {
    text: "If attack and defense differ, their average",
    examples: ["power>=4", "power>cost"],
  },
  attack: { text: "Attack power", isInName: true },
  defense: { text: "Defense power", isInName: true },
  owned: { text: "Copies you own", isInName: true },
  name: { text: "Card title" },
  word: { text: "Whole word in the rules" },
  text: { text: "Words in the rules" },
  hook: { text: "When the ability runs", isInName: true },
  scope: { text: "Where the ability applies", isInName: true },
  role: { text: "Who or what the ability applies to" },
  mode: { text: "May: the engine can do it. Not the printed “you may”" },
  reads: { text: "All checks, casting costs included" },
  payment: { text: "Checks before payment, such as mana" },
  otherread: { text: "Checks that are not before payment" },
  writes: { text: "What the ability changes" },
  op: { text: "Kind of engine step", isInName: true },
  effect: { text: "Engine step with its details" },
  read_at: { text: "When a check happens", isInName: true },
  binding: { text: "Engine rule behind the ability", isInName: true },
  min: { text: "Lowest quantity" },
  max: { text: "Highest quantity" },
};
