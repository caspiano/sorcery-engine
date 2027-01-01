import assert from "node:assert/strict";
import { test } from "bun:test";
import { fold } from "../src/data/names";
import {
  findRelation,
  hasPart,
  joinFilters,
  readFilters,
  splitQuery,
  togglePart,
} from "../src/search/query-text";
import { quote } from "../src/search/syntax";
import { hasCollection, rows, search } from "./helpers";

/** The catalogue's spelling of a value, as the page looks it up. */
function spellingOf(field: string, value: string): string | undefined {
  const isTermField = field === "scope" || field === "effect";
  const offered = ["element", "type", "subtype", "keyword", "cost", "scope", "effect"];
  if (hasCollection) offered.push("owned");
  if (!offered.includes(field)) return undefined;
  for (const { fields, abilities } of rows) {
    const values = isTermField
      ? abilities.flatMap(({ terms }) => terms.map((term) => term[field]))
      : [fields[field]].flat();
    const match = values.find((name) => name != null && fold(name) === value);
    if (match !== undefined) return String(match);
  }
}

const read = (query: string) => readFilters(query, spellingOf);

/** The simple filters in a query, as {field: {value: state}}. */
const filtersIn = (query: string) =>
  Object.fromEntries(
    [...read(query).selections].map(([field, { values }]) => [field, Object.fromEntries(values)]),
  );

test("typed filters come back with the catalogue's spelling", () => {
  const query =
    'element="Water" type=Minion !subtype:Spirit !subtype:Dragon subtype:faerie !owned:0 ';
  assert.deepEqual(filtersIn(query), {
    element: { Water: "included" },
    type: { Minion: "included" },
    subtype: { Spirit: "excluded", Dragon: "excluded", Faerie: "included" },
    ...(hasCollection ? { owned: { 0: "excluded" } } : {}),
  });
  if (hasCollection) assert.equal(read(query).text, "");
  assert.deepEqual(filtersIn("(type:Magic | type:Site) riptide"), {
    type: { Magic: "included", Site: "included" },
  });
  assert.deepEqual(filtersIn("affinity:Water"), { element: { Water: "included" } });
});

test("reading and writing filters never changes which cards match", () => {
  const queries = [
    "element:water type:minion !subtype:spirit cost<=3",
    "subtype:Faerie subtype:Spirit",
    "(element:water | element:fire) (element:air | element:earth)",
    "type:Minion | type:Site element:water",
    "(type:Magic | element:water) cost:2",
    "element:water !element:water",
    "!element:water element:water",
    "!(type:Site | type:Magic) draw",
    "{scope:adjacent op:ForceStep} type:Magic",
    'text:"draw a card" type:Magic',
    "effect:Write.Location scope:here",
    "effect=Write.Location.Replace type:Magic",
    "!!type:Site",
    '"type:Site"',
    "cost:2 cost:3",
    "",
  ];
  for (const query of queries) {
    const once = joinFilters(read(query));
    assert.deepEqual(search(once), search(query), query);
    assert.deepEqual(search(joinFilters(read(once))), search(query), query);
  }
});

test("values that must all match stay together", () => {
  const filters = read("element:water element:fire type:Minion");
  const element = filters.selections.get("element")!;
  assert.deepEqual([...element.values.keys()], ["Water", "Fire"]);
  assert(element.matchAll);
  assert.equal(filters.text, "");
  assert.equal(joinFilters(filters), "element:Water element:Fire type:Minion");
});

test("unfinished or unknown terms stay as text", () => {
  const queries = [
    "subtype:",
    "(type:Site",
    "type:Site |",
    "type:Nonsense",
    "cost:>2",
    ")",
    "type:Site ]",
  ];
  for (const query of queries) {
    assert.equal(read(query).selections.size, 0, query);
    assert.equal(joinFilters(read(query)), query);
  }
});

test("leaving out one part of a search keeps the others", () => {
  const query = 'type:Minion power>=3 (op:ForceStep | word:drag) "two words"';
  const parts = splitQuery(query)!.map((part) => part.text);
  assert.deepEqual(parts, ["type:Minion", "power>=3", "(op:ForceStep | word:drag)", '"two words"']);
  for (const part of parts) {
    assert.equal(togglePart(query, part), parts.filter((other) => other !== part).join(" "));
  }
});

test("quick filters narrow the current search and undo cleanly", () => {
  const term = "effect=Emit.Draw";
  const draws = new Set(search(term));
  const query = "element:water (type:Minion | type:Magic)";
  const narrowed = togglePart(query, term);
  assert.deepEqual(
    search(narrowed),
    search(query).filter((name) => draws.has(name)),
  );
  assert(hasPart(narrowed, term) && !hasPart(query, term));
  assert.equal(togglePart(narrowed, term), query);

  const either = "type:Minion | type:Magic";
  assert.deepEqual(
    search(togglePart(either, term)),
    search(either).filter((name) => draws.has(name)),
  );
});

test("the first related-card term is found", () => {
  const query = 'owned>0 similar:"Coy Nixie" cost<=3';
  assert.deepEqual(findRelation(query, ["similar", "with"]), {
    field: "similar",
    value: "Coy Nixie",
    text: 'similar:"Coy Nixie"',
  });
  assert.equal(findRelation("!similar:Drown", ["similar"]), null);
  assert.equal(quote("Coy Nixie"), '"Coy Nixie"');
});
