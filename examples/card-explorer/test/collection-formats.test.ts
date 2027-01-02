import assert from "node:assert/strict";
import { test } from "bun:test";
import { fold } from "../src/data/names";
import { textOf } from "../src/deck/file-text";
import { readOwned } from "../src/deck/import";
import { cards } from "./helpers";

/* The same two cards, as different apps write them. */

const byName = new Map(cards.map((card) => [fold(card.name), card]));
const read = (text: string) => {
  const { owned, unknown } = readOwned(text, (name) => byName.get(fold(name)));
  return { ...Object.fromEntries([...owned].map(([{ name }, n]) => [name, n])), unknown };
};
const expected = { Riptide: 3, "Philosopher's Stone": 1, unknown: [] };

const exports: Record<string, string> = {
  Curiosa:
    '\uFEFFCard Name,Card Slug,Quantity,Set Name,Printed At,Product,Finish,Notes\n"Riptide","riptide","2","Gothic","2025-12-05T07:00:00.000Z","Booster","Standard",""\n"Riptide","riptide","1","Beta","2023-11-10T07:00:00.000Z","Booster","Foil","a, ""b"""\n"Philosopher\'s Stone","philosophers_stone","1","Beta","","Booster","Standard",""',
  "older Curiosa":
    "card name,set,finish,product,quantity,notes\nRiptide,Beta,Standard,Booster,3,\nPhilosopher's Stone,Beta,Standard,Booster,1,",
  Kurio:
    "id,kind,folder,name,set,finish,quantity\n1,folder,Box,Riptide,Beta,Standard,3\n2,folder,Box,Philosopher's Stone,Beta,Foil,1\n3,wishlist,Wants,Riptide,Alpha,Foil,4",
  TCGplayer:
    "Quantity,Name,Simple Name,Set,Card Number,Set Code,Printing,Condition,Language,Rarity,Product ID,SKU\n3,Riptide (Foil),Riptide,Beta,12,BET,Foil,Near Mint,English,Ordinary,1,2\n1,Philosopher’s Stone,Philosopher’s Stone,Beta,13,BET,Normal,Near Mint,English,Unique,3,4",
  "TCGplayer without titles":
    "3,Riptide (Foil),Riptide,Beta,12,BET,Foil,Near Mint\n1,Philosopher's Stone,Philosopher's Stone,Beta,13,BET,Normal,Near Mint",
  "an app for many games":
    'Portfolio Name,Category,Set,Product Name,Card Number,Rarity,Quantity\nMain,Sorcery: Contested Realm,Beta,Riptide,12,Ordinary,3\nMain,Sorcery Contested Realm,Beta,"Philosopher\'s Stone",13,Unique,1\nMain,Pokemon,Base,Charizard,4,Rare,1',
  "a file that names its separator":
    "sep=,\nFolder Name,Quantity,Trade Quantity,Card Name,Set Name\nBox,3,2,Riptide,Beta\nBox,1,0,Philosopher's Stone,Beta",
  "a European spreadsheet": "Name;Qty\r\nRiptide;3\r\nPhilosopher's Stone;1\r\n",
  "a copied table": "Card\tCopies\nRiptide\t3\nPhilosopher's Stone\t1",
  "a count for each finish":
    "Card,Set,Standard,Foil\nRiptide,Beta,2,1\nPhilosopher's Stone,Beta,,1\nBless,Beta,0,0",
  "a checklist": "Name,Owned\nRiptide,3\nPhilosopher's Stone,1\nBless,0",
  "a row for each copy":
    "Name,Set\nRiptide,Beta\nRiptide,Beta\nRiptide,Alpha\nPhilosopher's Stone,Beta",
  "two columns": "Riptide,3\nPhilosopher's Stone,1",
  "a list": "3x Riptide\n1 Philosopher's Stone (Beta) [Foil]",
  JSON: '[{"card":{"name":"Riptide"},"quantity":3},{"name":"Philosopher\'s Stone","count":1}]',
};

for (const [app, text] of Object.entries(exports)) {
  test(`a collection can come from ${app}`, () => assert.deepEqual(read(text), expected));
}

test("a wrong name is reported and the rest is read", () => {
  const { unknown, ...owned } = read("Name,Quantity\nRiptide,3\nRiptyde,2");
  assert.deepEqual([owned, unknown], [{ Riptide: 3 }, ["2 Riptyde"]]);
  assert.deepEqual(read("Name,Quantity\nRiptyde,2").unknown, ["2 Riptyde"]);
});

test("files from spreadsheets are read in their own encoding", async () => {
  const utf16 = new Uint8Array(
    new Uint16Array(
      [0xfeff, ..."Maelström"].map((c) => (typeof c === "string" ? c.charCodeAt(0) : c)),
    ).buffer,
  );
  assert.equal(await textOf(new Blob([utf16])), "Maelström");
  const latin = Uint8Array.from("Maelström", (letter) => letter.charCodeAt(0));
  assert.equal(await textOf(new Blob([latin])), "Maelström");
  assert.equal(await textOf(new Blob(["Maelström"])), "Maelström");
  await assert.rejects(textOf(new Blob(["PK\u0003\u0004"])), /CSV/);
});
