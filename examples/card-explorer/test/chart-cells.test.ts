import assert from "node:assert/strict";
import { test } from "bun:test";
import { fold } from "../src/data/names";
import {
  block,
  type Cells,
  readChartQuery,
  requireCells,
  toggleCells,
  writeChartQuery,
} from "../src/search/chart-cells";
import { rows, search } from "./helpers";

function spellingOf(field: string, value: string): string | undefined {
  const values = rows.flatMap(({ fields }) => [fields[field]].flat());
  const match = values.find((name) => name != null && fold(String(name)) === value);
  return match == null ? undefined : String(match);
}

const axes = { x: "cost", y: "rarity" };
const write = (groups: Cells[], rest = "", on = axes) => writeChartQuery({ groups, rest }, on);
const read = (query: string, on = axes) => readChartQuery(query, on, spellingOf);

test("one block becomes ordinary filters", () => {
  assert.equal(write([block(["2"], ["Elite"])]), "cost:2 rarity:Elite");
  assert.equal(
    write([block(["2", "3"], ["Elite", "Unique"])], "type:Minion"),
    "type:Minion (cost:2 | cost:3) (rarity:Elite | rarity:Unique)",
  );
  assert.equal(
    write([block(["2"], ["Elite"])], "ward | stealth"),
    "(ward | stealth) cost:2 rarity:Elite",
  );
});

test("cells apart from each other find the cards in any of them", () => {
  const cells = toggleCells([block(["2"], ["Elite"])], block(["5"], ["Unique"]), false);
  const query = write(cells);
  assert.equal(query, "(cost:2 rarity:Elite | cost:5 rarity:Unique)");
  const wanted = new Set([...search("cost:2 rarity:Elite"), ...search("cost:5 rarity:Unique")]);
  assert.deepEqual(new Set(search(query)), wanted);
});

test("what the chart writes, it reads back", () => {
  const shape = toggleCells(
    [block(["1", "2", "3"], ["Elite", "Unique"])],
    block(["2"], ["Elite"]),
    true,
  );
  for (const groups of [shape, [block(["4"], ["Ordinary"])], [...shape, block(["3"], ["Elite"])]]) {
    const back = read(write(groups, "type:Minion !cost:9"));
    assert.equal(back.rest, "type:Minion !cost:9");
    assert.deepEqual(new Set(back.groups), new Set(groups));
  }
  const bars = { x: "element", y: "" };
  const query = write([block(["Air"], []), block(["Water", "Fire"], [])], "", bars);
  assert.equal(query, "element:Air (element:Water | element:Fire)");
  assert.equal(read(query, bars).groups.length, 2);
});

test("taking every cell away leaves the rest of the query", () => {
  const cells = block(["2"], ["Elite"]);
  assert.equal(write(toggleCells([cells], cells, true), "ward | stealth"), "ward | stealth");
});

test("narrowing requires every element, and the overlap of fields with one value", () => {
  const one = { x: false, y: false };
  const both = requireCells([block(["1", "2"], [])], block(["2", "3"], []), one);
  assert.deepEqual(both, [block(["2"], [])]);
  assert.deepEqual(requireCells(both, block(["7"], []), one), both);

  const bars = { x: "element", y: "" };
  const elements = requireCells([], block(["Air", "Water"], []), { x: true, y: false });
  const query = write(elements, "", bars);
  assert.equal(query, "element:Air element:Water");
  assert(search(query).length > 0);
  assert(search(query).length < search("element:Air").length);
});
