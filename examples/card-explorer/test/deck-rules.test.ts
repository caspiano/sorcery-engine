import assert from "node:assert/strict";
import { test } from "bun:test";
import { problemsOf, whyNotAdd } from "../src/deck/rules";
import type { Pile } from "../src/deck/zones";
import { cardOf, cards } from "./helpers";

type Counts = Record<string, number>;
const deckOf = (picks: Counts, collection: Counts = {}) => ({
  picks: new Map(Object.entries(picks)),
  collection: new Map(Object.entries(collection)),
});
const canAdd = (name: string, pile: Pile, picks: Counts, collection?: Counts) =>
  !whyNotAdd(cardOf(name), pile, deckOf(picks, collection), cardOf);

test("copies are limited by rarity, and the Collection counts", () => {
  for (const [rarity, most] of Object.entries({
    Ordinary: 4,
    Exceptional: 3,
    Elite: 2,
    Unique: 1,
  })) {
    const { name } = cards.find(
      (card) => card.rarity === rarity && card.type === "Magic" && !card.deckRules.length,
    )!;
    assert(canAdd(name, "picks", { [name]: most - 1 }), rarity);
    assert(!canAdd(name, "picks", { [name]: most }), rarity);
    assert(!canAdd(name, "collection", { [name]: most }), rarity);
    assert(!canAdd(name, "picks", { [name]: most - 1 }, { [name]: 1 }), rarity);
  }
});

test("the Collection holds ten cards", () => {
  const nine = { Bless: 4, Drown: 4, Riptide: 1 };
  assert(canAdd("Riptide", "collection", {}, nine));
  assert(!canAdd("Riptide", "collection", {}, { ...nine, Riptide: 2 }));
});

test("a deck has one Avatar, and others are Unique in the Collection", () => {
  assert(canAdd("Geomancer", "picks", {}));
  assert(!canAdd("Geomancer", "picks", { Waveshaper: 1 }));
  assert(canAdd("Geomancer", "collection", { Geomancer: 1 }));
  assert(!canAdd("Geomancer", "collection", {}, { Geomancer: 1 }));
});

test("cards can change the limits", () => {
  assert(canAdd("Grey Wolves", "picks", { "Grey Wolves": 30 }));
  assert(!canAdd("Grey Wolves", "collection", {}, { "Grey Wolves": 4 }));
  assert(canAdd("Treasure Map", "picks", { Seeker: 1, "Treasure Map": 9 }));
  assert(!canAdd("Treasure Map", "picks", { "Treasure Map": 9 }));
  assert(!canAdd("Valley", "picks", { Pathfinder: 1, Valley: 1 }));
  assert(canAdd("Valley", "picks", { Magician: 1, Valley: 3 }));
  assert(canAdd("Lilith", "picks", { Duplicator: 1, Lilith: 1 }));
  assert(!canAdd("Lilith", "picks", { Duplicator: 1, Lilith: 2 }));
  assert(!canAdd("Lilith", "collection", { Duplicator: 1, Lilith: 2 }));
  assert(!canAdd("Bless", "picks", { Duplicator: 1 }));
});

test("a deck that is over its limits says where", () => {
  assert.deepEqual(problemsOf(deckOf({ Waveshaper: 1, Riptide: 1 }), cardOf), []);
  const problems = problemsOf(deckOf({ Waveshaper: 1, Geomancer: 1, Lilith: 2 }), cardOf);
  assert.deepEqual(problems, ["One Avatar", "Lilith: 2, up to 1 of a unique card"]);
});
