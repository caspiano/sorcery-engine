import assert from "node:assert/strict";
import { test } from "bun:test";
import { compile, UnknownFieldError } from "../src/search/compile";
import { checkSearch, rows, search, testWithExtra } from "./helpers";

test("whole word versus fragment", () => {
  assert(search("text:here").length > search("word:here").length);
  checkSearch("word:adjacent", { finds: ["Riptide"] });
  checkSearch('"draw a card"', { finds: ["Riptide"] });
});

test("grouping, numeric threshold and missing values", () => {
  checkSearch("(element:water | element:air) elements:1 water>=1 cost<=2", { finds: ["Riptide"] });
  checkSearch("cost<=0", { misses: ["Kelp Cavern"] });
  checkSearch('name:"Brocéliande"', { finds: ["Brocéliande"] });
  assert.deepEqual(search('name:"Broceliande"'), search('name:"Brocéliande"'));
  assert(search("element:water !elements:1").length);
});

test("bare words match names, keywords and rules while explicit fields stay narrow", () => {
  checkSearch("riptide", { finds: ["Riptide"] });
  checkSearch("text:riptide", { misses: ["Riptide"] });
  const submerge = search("keyword:submerge");
  assert(search("subm").length > submerge.length);
  assert.equal(search("!keyword:submerge").length + submerge.length, rows.length);
});

test("braces stay on one ability and brackets on one term", () => {
  // Riptide draws in one ability and checks adjacent sites in another.
  checkSearch("op:ForceStep effect=Emit.Draw", { finds: ["Riptide"] });
  checkSearch("{op:ForceStep effect=Emit.Draw}", { misses: ["Riptide"] });
  checkSearch("{[scope:adjacent op:Read] op:ForceStep}", { finds: ["Riptide"] });
  checkSearch("[scope:adjacent op:ForceStep]", { misses: ["Riptide"] });
  checkSearch("[scope:AtDestination effect=Write.Location.Replace]", { finds: ["Riptide"] });
  checkSearch("{reads:water writes:location effect=Emit.Draw}", { misses: ["Riptide"] });
  checkSearch("reads:water writes:location effect=Emit.Draw", { finds: ["Riptide"] });
  checkSearch("{[reads:water scope:adjacent] [writes:location scope:here]}", {
    finds: ["Fire Harpoons!"],
  });
});

test("malformed or unsupported queries are rejected", () => {
  const malformed = ["[", "(word:here", 'text:"', "scope:here |", "[op:Read {mode:May}]"];
  const unsupported = ["oops:abc", "word>abc", "cost:none"];
  for (const query of [...malformed, ...unsupported]) assert.throws(() => compile(query), query);
  assert.throws(() => compile("owned>0", { knowsOwned: false }));
  assert.throws(() => compile("does:"), /Expected a value/);
  assert.throws(() => compile("does:draws to:)"), /Expected a value/);
});

test("an unknown field is named in the error", () => {
  for (const query of ["oops>3", "oops:3"]) {
    assert.throws(() => compile(query), /^Error: Unknown field oops$/, query);
  }
  const typos = {
    "powr>3": "power",
    "elemnt:water": "element",
    "cots<3": "cost",
    "conter:Nixie": "counters",
  };
  for (const [query, suggestion] of Object.entries(typos)) {
    assert.throws(
      () => compile(query),
      (error) => error instanceof UnknownFieldError && error.suggestion === suggestion,
      query,
    );
  }
  assert.throws(() => compile("type>3"), /Ordering requires a numeric field/);
});

test("power counts the way the rules do", () => {
  const units = rows.filter(({ card }) => card.attack != null);
  const uneven = units.filter(({ card }) => card.defence != null && card.defence !== card.attack);
  assert(units.length > 500 && uneven.length > 20);
  for (const row of units) {
    const { attack, defence, name } = row.card;
    const expected = uneven.includes(row) ? Math.floor((attack! + defence!) / 2) : attack;
    assert.equal(row.fields.power, expected, name);
  }
  // Black Knight attacks for 5 and survives with 3, so he counts as 4.
  checkSearch("power:4", { finds: ["Black Knight"] });
  checkSearch("power>=5", { misses: ["Black Knight"] });
  const strong = units.filter((row) => Number(row.fields.power) >= 4);
  assert.deepEqual(
    search("power>=4"),
    strong.map((row) => row.card.name),
  );
  assert.equal(search("power>=0").length, units.length);
  checkSearch("!power>=0", { misses: units.map((row) => row.card.name) });
});

test("two numbers on a card can be compared", () => {
  const efficient = rows.filter(({ card, fields }) => {
    return fields.power != null && card.cost != null && Number(fields.power) > card.cost;
  });
  assert(efficient.length);
  assert.deepEqual(
    search("power>cost"),
    efficient.map((row) => row.card.name),
  );
  assert.deepEqual(search("attack>defence"), search("defense<attack"));
  const comparisons = ["attack>defense", "attack<defense", "attack=defense"];
  const total = comparisons.reduce((sum, query) => sum + search(query).length, 0);
  const withBoth = rows.filter(({ card }) => card.attack != null && card.defence != null);
  assert.equal(total, withBoth.length);
  for (const query of ["power>type", "power>strong", "min>cost"]) {
    assert.throws(() => compile(query), /Expected a number/, query);
  }
});

test("every card is either owned or not", () => {
  assert.equal(search("owned>0").length + search("owned:0").length, rows.length);
});

test("the element of a card is independent from what it changes", () => {
  checkSearch("writes:water !element:water", { finds: ["Waveshaper"] });
});

test("quantities stay on the specified read", () => {
  const thresholdOf = (amount: string) =>
    `[reads:Threshold read_at:BeforePayment condition:water ${amount}]`;
  checkSearch(thresholdOf("min>=2"), { finds: ["Abyssal Assault"], misses: ["Riptide"] });
  checkSearch(thresholdOf("max=1"), { finds: ["Riptide"] });
});

test("checks before payment are kept apart from later reads", () => {
  const card = "Abyssal Assault";
  checkSearch("reads:Mana", { finds: [card] });
  checkSearch("payment:Mana", { finds: [card] });
  checkSearch("otherread:Mana", { finds: ["Bridge Troll"], misses: [card] });
  checkSearch("otherread:Power", { finds: [card] });
  checkSearch("ability:Genesis", { finds: ["Kelp Cavern"] });
});

test("several elements can be required together", () => {
  const examples = { finds: ["Black Knight"], misses: ["Coy Nixie"] };
  checkSearch("element:water element:fire", examples);
  checkSearch("elements>=2", examples);
  assert.equal(search("element:none").length, search("elements=0").length);
});

test("words from older links and other games still work", () => {
  const current = {
    "strength>=4": "power>=4",
    "defence>=5": "defense>=5",
    "affinity:water colors:1": "element:water elements:1",
    "affinity:colourless": "element:none",
    "does:mills": 'does:"discards from a spellbook"',
    'does:"takes control"': 'does:"gains control"',
    'does:"gains life"': "does:heals",
    'does:"gives mana"': 'does:"provides mana"',
  };
  for (const [older, query] of Object.entries(current)) {
    assert(search(query).length, query);
    assert.deepEqual(search(older), search(query), older);
  }
});

testWithExtra("filters side by side describe one effect", () => {
  // Drawing yourself does not match an opponent.
  const theirs = search("does:draws to:opponent");
  const opposing = new Set(search("to:opponent"));
  const ofEither = search("does:draws").filter((name) => opposing.has(name));
  assert(theirs.length && theirs.length < ofEither.length);
  assert.deepEqual(search("to:opponent does:draws"), theirs);
  assert.deepEqual(search("[does:draws to:opponent]"), theirs);
  assert.equal(search("!does:draws").length, rows.length - search("does:draws").length);
});

test("words that every object has are ordinary words in a search", () => {
  for (const word of ["constructor", "toString", "__proto__"]) {
    assert.throws(() => compile(`${word}:1`), UnknownFieldError);
    assert.equal(search(`hook:${word}`).length, 0);
  }
});
