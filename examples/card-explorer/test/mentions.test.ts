import assert from "node:assert/strict";
import { test } from "bun:test";
import { createMentionFinder } from "../src/data/mentions";
import { cards } from "./helpers";

const mentionsIn = createMentionFinder(cards);
const namesIn = (name: string) => {
  const card = cards.find((other) => other.name === name)!;
  return card.text
    .split("\n")
    .flatMap((line) => mentionsIn(card, line))
    .map((mention) => mention.name);
};

test("the text of a card leads to the cards it names", () => {
  assert.deepEqual(namesIn("Release the Hounds"), ["Hellhounds"]);
  assert.deepEqual(namesIn("Young Master Damion"), ["Ghoul"]);
  assert.deepEqual(namesIn("Druid"), ["Tawny", "Bruin"]);
  assert.deepEqual(namesIn("Seeker"), ["Treasure Map"]);
  assert.deepEqual(namesIn("Avatar of Fire"), ["Fireball"]);
  assert(namesIn("Gift of the Frog").includes("Frog"));
});

test("words of the game are not cards", () => {
  // Charge is a keyword, Spirit a subtype, and the others are instructions.
  assert.deepEqual(namesIn("Evil Presence"), []);
  for (const name of ["Frost Nova", "Displace", "Landslide", "Wrath of the Sea", "Mudslide"]) {
    assert.deepEqual(namesIn(name), [], name);
  }
  assert.deepEqual(namesIn("13 Treasures of Britain"), []);
  assert.deepEqual(namesIn("Hamlet's Ablaze!"), []);
});
