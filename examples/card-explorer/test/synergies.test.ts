import assert from "node:assert/strict";
import { test } from "bun:test";
import { checkSearch, lookup, rows } from "./helpers";

const { within, missing, fit, gather } = lookup.synergies;

test("a synergy needs one card that uses an idea and another that brings it", () => {
  const [ward] = within(["Bless", "Bane of Aventis", "Riptide"]);
  assert.deepEqual(ward, { idea: "Ward", uses: ["Bane of Aventis"], brings: ["Bless"] });
  // Each of these gives Ward and neither needs it.
  assert.deepEqual(within(["Bless"]), []);
  // One card on both sides does not work with itself.
  assert(!within(["Savior"]).length);
});

test("cards that hurt an idea do not work with it", () => {
  for (const hater of ["Exorcism", "Satanic Panic", "Sir Galahad", "Unravel"]) {
    const ideas = within([hater, "Fallen Angel", "Flayer"]).filter(({ uses }) =>
      uses.includes(hater),
    );
    assert.deepEqual(ideas, [], hater);
  }
  assert(within(["Fallen Angel", "Flayer"]).some(({ idea }) => idea === "Demon"));
  checkSearch('interacts:"works against demon"', {
    finds: ["Exorcism", "Satanic Panic", "Sir Galahad"],
    misses: ["Fallen Angel", "Blunderbore"],
  });
  // A card that says its own name is not about its type.
  checkSearch('interacts:"mentions beast"', { finds: ["Pond"], misses: ["Questing Beast"] });
});

test("punishing a state works with the cards that cause it", () => {
  const disabled = within(["Shatter", "Freeze"]).find(({ idea }) => idea === "disabled");
  assert.deepEqual(disabled, { idea: "disabled", uses: ["Shatter"], brings: ["Freeze"] });
});

test("an idea that no card in the deck brings is reported", () => {
  const ideas = (deck: string[]) => missing(deck).map(({ idea }) => idea);
  assert(ideas(["Fallen Angel"]).includes("Demon"));
  assert(!ideas(["Fallen Angel", "Flayer"]).includes("Demon"));
});

test("other cards fit by the other side of an idea", () => {
  const deck = gather(
    new Map([
      ["Bane of Aventis", 1],
      ["Abyssal Assault", 1],
    ]),
  );
  assert.deepEqual(fit("Bless", deck).shared[0].to, ["Bane of Aventis"]);
  assert(fit("Lacuna Entity", deck).shared.some(({ idea }) => idea === "Monster"));
  assert.equal(fit("Riptide", deck).score, 0);
});

test("sites change which cards fit", () => {
  const streams = gather(new Map([["Stream", 4]]));
  const valleys = gather(new Map([["Valley", 4]]));
  const score = (name: string, deck = streams) => fit(name, deck).score;
  // Submerge needs water. Drown only needs to be cast.
  assert.deepEqual(fit("Coy Nixie", streams).shared[0].from, ["Stream"]);
  assert(score("Coy Nixie") > score("Drown") && score("Drown") > 0, String(score("Drown")));
  assert(score("Coy Nixie") > score("Coy Nixie", valleys));
  assert(score("Landslide", valleys) > score("Landslide"));
  // Mixed sites cast a card of either element.
  const both = gather(new Map(Object.entries({ Stream: 2, Valley: 2 })));
  assert(score("Coy Nixie", both) > score("Coy Nixie", valleys));
});

test("a card's own heading is not a use of Genesis, whatever it needs", () => {
  for (const { card } of rows.filter(({ card }) => /^(\([AEFW]\))+ [–—] Genesis/.test(card.text))) {
    const ideas = missing([card.name]).concat(within([card.name, "Apprentice Wizard"]));
    assert(!ideas.some(({ idea }) => idea === "Genesis"), card.name);
  }
});
