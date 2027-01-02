import assert from "node:assert/strict";
import { test } from "bun:test";
import { fold } from "../src/data/names";
import type { Card } from "../src/data/types";
import { readDeck } from "../src/deck/import";
import { costCurve, formatDecklist } from "../src/deck/export";
import { zonesOf } from "../src/deck/zones";
import { cardOf, cards } from "./helpers";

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
  const { picks, collection, unknown, skipped } = readDeck(list, find);
  const byName = (copies: Map<Card, number>) =>
    Object.fromEntries([...copies].map(([card, count]) => [card.name, count]));
  assert.deepEqual(byName(picks), {
    Waveshaper: 1,
    "Stinging Kelp": 4,
    Maelström: 1,
    Riptide: 2,
    "13 Treasures of Britain": 1,
  });
  assert.deepEqual(unknown, ["1 Not A Card"]);
  assert.deepEqual(byName(collection), { Drown: 3 });
  assert.equal(skipped, 0);
  const again = readDeck(formatDecklist({ picks, collection }), find);
  assert.deepEqual(byName(again.picks), byName(picks));
  assert.deepEqual(byName(again.collection), byName(collection));
});

test("an Avatar without an Atlas keeps its sites in the Spellbook", () => {
  const titles = (...names: string[]) => zonesOf(names.map(cardOf)).map(({ title }) => title);
  assert.deepEqual(titles("Waveshaper"), ["Avatar", "Atlas", "Spellbook", "Collection"]);
  assert.deepEqual(titles("Magician"), ["Avatar", "Spellbook", "Collection"]);
  const picks = new Map(["Magician", "Stream", "Riptide"].map((name) => [cardOf(name), 1]));
  const list = formatDecklist({ picks, collection: new Map([[cardOf("Consecrated Ground"), 1]]) });
  assert.equal(
    list,
    "# Avatar\n1 Magician\n\n# Spellbook\n1 Riptide\n1 Stream\n\n# Collection\n1 Consecrated Ground\n",
  );
});

test("a token in a list is left out of the deck", () => {
  const { picks, skipped } = readDeck("2 Riptide\n3 Skeleton", (name) =>
    cards.find((card) => card.name === name),
  );
  assert.deepEqual(
    [...picks.keys()].map(({ name }) => name),
    ["Riptide"],
  );
  assert.equal(skipped, 3);
});
