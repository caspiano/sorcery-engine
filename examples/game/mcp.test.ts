import { expect, test } from "bun:test";
import { catalogueTools, tools } from "./mcp";
import type { Card } from "./agents";

test("MCP search pages and hand IDs resolve to the same complete definitions", () => {
  const card: Card = {
    type: "Minion",
    name: "One",
    rarity: "Ordinary",
    elements: ["Fire"],
    text: "Haste",
    cost: 2,
    thresholds: { fire: 1 },
    attack: 2,
    defence: 1,
  };
  const catalogue = catalogueTools(
    new Map([
      [12, card],
      [19, { ...card, name: "Two" }],
    ]),
  );
  const first = catalogue.search({ type: "Minion", element: "Fire", query: "haste", limit: 1 });
  expect(first).toEqual({ total: 2, next_offset: 1, cards: [{ id: 12, ...card }] });
  const second = catalogue.search({ offset: first.next_offset });
  expect(second.next_offset).toBeNull();
  expect(second.cards).toEqual(catalogue.get({ names: ["Two"] }).cards);
  expect(second.cards).toEqual(catalogue.get({ ids: [19] }).cards);
  expect(() => catalogue.get({ ids: [20] })).toThrow("Unknown card");
  expect(() => catalogue.search({ offset: -1 })).toThrow("Invalid page");
});

test("all advertised MCP tools expose object schemas and declare required arguments", () => {
  for (const { inputSchema } of tools) {
    expect(inputSchema.type).toBe("object");
    for (const field of inputSchema.required) expect(inputSchema.properties).toHaveProperty(field);
  }
});
