import { expect, test } from "bun:test";
import { model, modelPlayer, type Card } from "./agents";

test("model players retain independent deck plans and send only the supplied position", async () => {
  const original = globalThis.fetch;
  const key = process.env.OPENAI_API_KEY;
  process.env.OPENAI_API_KEY = "offline-test";
  const signal = new AbortController().signal;
  const cards = ["Avatar", "Site", "Minion"].map((type) => ({
    type,
    name: type,
    rarity: "Ordinary",
  })) as Card[];
  const plans: string[] = [];
  let count = 0;
  try {
    globalThis.fetch = (async (_, init) => {
      const body = JSON.parse(String(init?.body));
      expect(body.model).toBe(model);
      expect(body.reasoning.effort).toBe("low");
      expect(body.store).toBe(false);
      const input = JSON.parse(body.input);
      if (input.plan) plans.push(input.plan);
      const response = input.plan
        ? { index: 1 }
        : {
            avatar: "Avatar",
            sites: Array(8).fill("Site"),
            spells: Array(15).fill("Minion"),
            plan: "plan" + count++,
          };
      return Response.json({
        output: [{ type: "message", content: [{ type: "output_text", text: JSON.stringify(response) }] }],
      });
    }) as typeof fetch;
    const a = modelPlayer(),
      b = modelPlayer();
    const decks = await Promise.all([a.build!(cards, signal), b.build!(cards, signal)]);
    expect(decks[0].atlas).toHaveLength(30);
    expect(decks[0].spellbook).toHaveLength(60);
    const position = {
      seat: 1,
      view: {},
      choices: [{ variant: "A" }, { variant: "B" }],
      cards: {},
      events: [],
    };
    expect(await b.choose(position, signal)).toBe(1);
    expect(await a.choose({ ...position, seat: 0 }, signal)).toBe(1);
    expect(plans).toEqual(["plan1", "plan0"]);
  } finally {
    globalThis.fetch = original;
    if (key == null) delete process.env.OPENAI_API_KEY;
    else process.env.OPENAI_API_KEY = key;
  }
});
