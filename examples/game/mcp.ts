import type { Card } from "./agents";

const string = { type: "string" };
const integer = { type: "integer", minimum: 0 };
const names = { type: "array", items: string };
const deck = { avatar: string, atlas: names, spellbook: names, collection: names };
const requiredDeck = ["avatar", "atlas", "spellbook"];
function tool(
  name: string,
  description: string,
  properties: Record<string, unknown> = {},
  required: string[] = [],
) {
  return {
    name,
    description,
    inputSchema: { type: "object", properties, required, additionalProperties: false },
  };
}

export const tools = [
  tool(
    "search_cards",
    "Browse full engine definitions. Filter by type (e.g. Avatar or Site), element, rarity or text in name/rules. Continue at next_offset.",
    {
      type: string,
      element: string,
      rarity: string,
      query: string,
      offset: integer,
      limit: { type: "integer", minimum: 1, maximum: 50 },
    },
  ),
  tool("get_cards", "Look up exact card names or card IDs from your observation. Supply names or ids.", {
    names,
    ids: { type: "array", items: integer },
  }),
  tool(
    "validate_deck",
    "Check Constructed rules without joining. Repeat names for copies.",
    deck,
    requiredDeck,
  ),
  tool(
    "register_deck",
    "Join a new match with a valid deck. Both registrations start play and replace the current match.",
    { ...deck, playerName: string },
    requiredDeck,
  ),
  tool(
    "observe_match",
    "Your seat, match, revision, pending seats and private view. Optionally wait for a decision or game end.",
    { wait_ms: { ...integer, maximum: 15000 } },
  ),
  tool("list_choices", "Indexed legal choices at this revision, in visible_choices order."),
  tool(
    "submit_choice",
    "Play a zero-based Visible index for the observed match and revision.",
    {
      match: string,
      revision: integer,
      choice: {
        type: "object",
        properties: { Visible: integer },
        required: ["Visible"],
        additionalProperties: false,
      },
    },
    ["match", "revision", "choice"],
  ),
  tool("recent_events", "Read events visible to your seat after a revision.", { since_revision: integer }),
];

export function catalogueTools(cards: Map<number, Card>) {
  const definitions = Array.from(cards, ([id, card]) => ({ id, ...card }));
  const byId = new Map(definitions.map((c) => [c.id, c]));
  const byName = new Map(definitions.map((c) => [c.name, c]));
  return {
    search({ type, rarity, element, query = "", offset = 0, limit = 20 }: Record<string, any>) {
      if (!Number.isSafeInteger(offset) || offset < 0 || !Number.isSafeInteger(limit) || limit < 1)
        throw Error("Invalid page");
      const term = query.toLowerCase();
      const matches = definitions.filter(
        (c) =>
          (!type || c.type === type) &&
          (!rarity || c.rarity === rarity) &&
          (!element || c.elements?.includes(element)) &&
          (!term || c.name.toLowerCase().includes(term) || c.text?.toLowerCase().includes(term)),
      );
      const end = offset + Math.min(limit, 50);
      return {
        cards: matches.slice(offset, end),
        total: matches.length,
        next_offset: end < matches.length ? end : null,
      };
    },
    get({ ids = [], names = [] }: { ids?: number[]; names?: string[] }) {
      const keys = [...ids, ...names];
      if (!keys.length || keys.length > 50) throw Error("Supply 1–50 card ids or names");
      return {
        cards: keys.map((key) => {
          const card = typeof key === "number" ? byId.get(key) : byName.get(key);
          if (!card) throw Error("Unknown card: " + key);
          return card;
        }),
      };
    },
  };
}
