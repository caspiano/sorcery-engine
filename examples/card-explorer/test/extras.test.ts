import assert from "node:assert/strict";
import { test } from "bun:test";
import { createExtrasLookup } from "../src/deck/extras";
import { rows } from "./helpers";

const extrasFor = createExtrasLookup(rows);
const extras = (copies: Record<string, number>) =>
  extrasFor(new Map(Object.entries(copies))).map(({ name, count }) => [name, count]);

test("each trap needs the basic site of its element", () => {
  assert.deepEqual(extras({ "Spike Trap": 3, Landslide: 1, Avalanche: 2 }), [
    ["Spire", 2],
    ["Valley", 4],
  ]);
});

test("tokens are named once, without a number", () => {
  assert.deepEqual(extras({ "Star-seeds of Uhr": 2, Geomancer: 1 }), [["Rubble", null]]);
  assert.deepEqual(extras({ "Border Militia": 1, Forge: 1, "Blue Knight": 1, Exhume: 1 }), [
    ["Foot Soldier", null],
    ["Lance", null],
    ["Skeleton", null],
  ]);
});

test("a token that is only a cost or a condition is not needed", () => {
  assert.deepEqual(extras({ "Barrow Wight": 1, "Clay Golem": 1, "Rest in Peace": 1 }), []);
});
