import assert from "node:assert/strict";
import { test } from "bun:test";
import { fold } from "../src/data/names";
import { deckAddress, readDeck } from "../src/search/deck-formats";
import { cards } from "./helpers";

const byName = new Map(cards.map((card) => [fold(card.name), card]));
const read = (text: string) => {
  const { copies, collection, ...rest } = readDeck(text, (name) => byName.get(fold(name)));
  const named = (part: typeof copies) =>
    Object.fromEntries([...part].map(([{ name }, n]) => [name, n]));
  return { ...rest, copies: named(copies), collection: named(collection) };
};

const copies = { Waveshaper: 1, Maelström: 2, Riptide: 3 };
const expected = { copies, collection: { Drown: 4 }, unknown: [], skipped: 0 };

test("lists are read in the ways people write them", () => {
  const list = "Avatar (1)\nWaveshaper\n\nSites (2)\n- 2x Maelstrom\n[Spellbook]\nRiptide x3\n";
  assert.deepEqual(read(list + "Sideboard:\n4 Drown"), { name: "", ...expected });
  const maybe = read(list + "Maybeboard:\n4 Drown");
  assert.deepEqual([maybe.copies, maybe.collection, maybe.skipped], [copies, {}, 4]);
  assert.deepEqual(read("2 Riptide (Beta)\n1 Riptide [Foil]").copies, { Riptide: 3 });
});

test("CSV needs a name and a quantity, in any order and among other columns", () => {
  const csv =
    '\uFEFFQuantity,Zone,Name,Notes\r\n1,avatar,Waveshaper,\r\n2,atlas,"Maelström","a, ""b""\nc"\r\n' +
    "3,main,Riptide,\r\n4,side,Drown,\r\n";
  assert.deepEqual(read(csv), { name: "", ...expected });
  assert.deepEqual(read("name\tcount\nRiptide\t3").copies, { Riptide: 3 });
  assert.deepEqual(read("name,quantity\nRiptide,lots").unknown, ["NaN Riptide"]);
});

test("JSON is read as sorcerytcg.com and the common exports write it", () => {
  const site = {
    name: "Deep",
    avatar: [{ name: "Waveshaper", quantity: 1 }],
    atlas: [{ name: "Maelström", quantity: 2 }],
    spellbook: [{ name: "Riptide", quantity: 3 }],
    sideboard: [{ name: "Drown", quantity: 4 }],
  };
  const map = {
    name: "Deep",
    avatar: "Waveshaper",
    atlas: { Maelström: 2 },
    spellbook: { Riptide: 3 },
    collection: { Drown: 4 },
  };
  const lines = {
    version: 1,
    deck: {
      name: "Deep",
      lines: [
        { zone: "avatar", name: "Waveshaper", quantity: 1 },
        { zone: "atlas", name: "Maelström", quantity: 2 },
        { zone: "spellbook", name: "Riptide", quantity: 3 },
        { zone: "reserve", name: "Drown", quantity: 4 },
      ],
    },
  };
  for (const deck of [site, map, lines, [map]]) {
    assert.deepEqual(read(JSON.stringify(deck)), { name: "Deep", ...expected });
  }
  assert.throws(() => read(JSON.stringify([map, map])), /2 decks/);
  assert.throws(() => read('{"name":'), /broken/);
  assert.throws(() => read('{"name":"Empty"}'), /no deck/);
});

test("only links to decks on the official site are followed", () => {
  const id = "cmwfk6chk000002ld7zovtp66";
  const address = `https://api.sorcerytcg.com/api/decks/${id}`;
  assert.equal(deckAddress(`https://sorcerytcg.com/decks/${id}`), address);
  assert.equal(deckAddress(` https://curiosa.io/decks/${id}/view?x=1 `), address);
  assert.equal(deckAddress("1 Riptide"), undefined);
  for (const link of [
    `https://example.com/decks/${id}`,
    `https://sorcerytcg.com.example.com/decks/${id}`,
    "https://sorcerytcg.com/cards",
  ]) {
    assert.throws(() => deckAddress(link), /Only links/);
  }
});
