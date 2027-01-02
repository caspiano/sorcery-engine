import assert from "node:assert/strict";
import { test } from "bun:test";
import { fold } from "../src/data/names";
import type { Card } from "../src/data/types";
import { readDeck } from "../src/search/deck-formats";
import { costCurve, formatDecklist } from "../src/search/decklist";
import { cards } from "./helpers";

test("the cost curve keeps gaps and separates cards without a cost", () => {
  const curve = costCurve([
    { cost: 1, count: 2 },
    { cost: 3, count: 1 },
    { cost: null, count: 4 },
  ]);
  assert.deepEqual(curve, {
    withoutCost: 4,
    bars: [
      { cost: 0, count: 0 },
      { cost: 1, count: 2 },
      { cost: 2, count: 0 },
      { cost: 3, count: 1 },
    ],
  });
  assert.deepEqual(costCurve([]), { withoutCost: 0, bars: [] });
});

test("deck lists survive a round trip and report what was left out", () => {
  const cardsByKey = new Map(cards.map((card) => [fold(card.name), card]));
  const find = (name: string) => cardsByKey.get(fold(name));
  const list = `
Avatar
1 Waveshaper

Atlas
4 Stinging Kelp
1 Maelstrom

Spellbook
2x Riptide
13 Treasures of Britain
Not A Card

Collection
3 Drown
`;
  const { copies, collection, unknown, skipped } = readDeck(list, find);
  const byName = (copies: Map<Card, number>) =>
    Object.fromEntries([...copies].map(([card, count]) => [card.name, count]));
  assert.deepEqual(byName(copies), {
    Waveshaper: 1,
    "Stinging Kelp": 4,
    Maelström: 1,
    Riptide: 2,
    "13 Treasures of Britain": 1,
  });
  assert.deepEqual(unknown, ["1 Not A Card"]);
  assert.deepEqual(byName(collection), { Drown: 3 });
  assert.equal(skipped, 0);
  const again = readDeck(formatDecklist(copies, collection), find);
  assert.deepEqual(byName(again.copies), byName(copies));
  assert.deepEqual(byName(again.collection), byName(collection));
});
