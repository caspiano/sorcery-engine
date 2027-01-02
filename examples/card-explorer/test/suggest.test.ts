import assert from "node:assert/strict";
import { test } from "bun:test";
import { fieldHelp } from "../src/search/field-help";
import { checkSearch, related, rows, search, suggest, suggestions, testWithExtra } from "./helpers";

const labels = (query: string) => suggestions(query).map((item) => item.label);
const find = (query: string, label: string) =>
  suggestions(query).find((item) => item.label === label);

test("terms are discovered and cards counted once across their abilities", () => {
  assert(labels("").includes("keyword:"));
  assert.equal(find("subm", "keyword:submerge")?.count, search("keyword:submerge").length);
  for (const label of ["scope:Adjacent", "word:adjacent"]) {
    assert.equal(find("adj", label)?.count, search(label).length, label);
  }
  assert.equal(suggestions('name:"The lady')[0].insert, '"The Lady of the Lake"');
  assert.equal(suggestions("cost<=3")[0].label, "cost<=3");
});

test("completing inside a negated term keeps the surrounding query", () => {
  const query = "![reads:wat scope:here] cost<=3";
  const { start, end, items } = suggest(query, query.indexOf("wat") + 2);
  const water = items.find((item) => item.label === "reads:Water")!;
  const completed = query.slice(0, start) + water.insert + query.slice(end);
  assert.equal(completed, "![reads:Water scope:here] cost<=3");
});

test("only values that the other filters leave are suggested", () => {
  assert.deepEqual(suggestions("name:Riptide keyword:"), []);
  assert.deepEqual(suggestions("name:Unknowncardxyz scope:"), []);
  assert(!labels("name:Riptide ").includes("keyword:"));
  const count = find("element:water keyword:", "keyword:submerge")?.count;
  assert.equal(count, search("element:water keyword:submerge").length);
  assert.equal(count, 38);
});

test("completions inside brackets stay on the same ability or term", () => {
  assert.deepEqual(labels("name:Riptide [scope:Adjacent op:"), ["op:Read"]);
  assert(!labels("name:Riptide {op:ForceStep effect:Emit.").includes("effect:Emit.Draw"));
  assert(labels("name:Riptide effect:Emit.").includes("effect:Emit.Draw"));
});

test("filters after the caret still count", () => {
  const query = "!keyword:su element:water";
  const [first] = suggestions(query, query.indexOf(" element"));
  assert.equal(first.count, search("element:water keyword:submerge").length);
  assert.deepEqual(labels("name:Riptide (type:minion | type:"), ["type:Magic"]);
  assert.deepEqual(labels('name:"Unland Eel" keyword:'), ["keyword:submerge"]);
});

test("the number beside any suggestion is the number of cards it finds", () => {
  const fields =
    "ability condition binding consumer effect name type keyword subtype word does hook scope writes";
  for (const filters of [
    "type:Magic cost:1 ",
    "element:water type:Minion ",
    "(type:Site | type:Aura) ",
  ]) {
    for (const field of fields.split(" ")) {
      const { start, items } = suggest(`${filters}${field}:`);
      for (const { label, insert, count } of items.filter((item) => item.count).slice(0, 8)) {
        const completed = `${filters}${field}:`.slice(0, start) + insert;
        assert.equal(count, search(completed).length, filters + label);
      }
    }
  }
});

test("a field that finds a value inside a longer one counts the longer ones too", () => {
  const countWater = (operator: string) =>
    find(`element:water type:Minion condition${operator}water`, `condition${operator}water`)!
      .count!;
  assert(countWater(":") > countWater("="));
  assert.equal(countWater("="), search("element:water type:Minion condition=water").length);
});

test("a number filter suggests only useful values and says how many cards each finds", () => {
  for (const typed of ["power", "pow", "strength"]) {
    assert.equal(suggestions(typed)[0].label, "power:", typed);
  }
  for (const filters of ["type:Minion element:water ", ""]) {
    for (const operator of [">", "<", ">=", "<=", ":"]) {
      const typed = `${filters}power${operator}`;
      const items = suggestions(typed);
      assert(items.length > 5, typed);
      for (const { insert, count } of items) {
        assert(count, typed + insert);
        assert.equal(count, search(typed + insert).length, typed + insert);
      }
    }
  }
  assert.deepEqual(suggestions("type>"), []);
});

testWithExtra("the number beside an idea counts only cards that pass the other filters", () => {
  const ideasFor = (query: string) =>
    suggestions(query).filter((item) => /^interacts:./.test(item.label));
  const typedAfterFilters = [
    ["type:Magic cost:1 ", "interacts:"],
    ["type:Magic cost:1 ", "!interacts:wa"],
    ["(type:Site | type:Aura) ", "ward"],
    ["", "interacts:"],
  ];
  for (const [filters, typed] of typedAfterFilters) {
    const ideas = ideasFor(filters + typed);
    const total = filters ? search(filters).length : rows.length;
    assert(ideas.length, filters + typed);
    for (const { label, count } of ideas) {
      assert(count! > 0 && count! <= total, label);
      assert.equal(count, search(filters + label).length, filters + label);
    }
  }
  assert.deepEqual(ideasFor("name:Riptide interacts:ward"), []);
  assert.deepEqual(ideasFor("name:Unknowncardxyz interacts:"), []);
  checkSearch("interacts:ward", { misses: ["Riptide"] });
});

test("every term in the field help finds cards", () => {
  for (const [field, { examples = [] }] of Object.entries(fieldHelp)) {
    if (!examples.length || (field === "counters" && !related.duels)) continue;
    assert(search(examples.join(" ")).length, `${field}: ${examples.join(" ")}`);
  }
});
