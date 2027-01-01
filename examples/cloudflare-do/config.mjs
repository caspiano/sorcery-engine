// Prints a match config. Card IDs belong to one engine build, so resolve them from names.
import { readFileSync } from "node:fs";
import { initSync, resolveCard } from "sorcery-engine-wasm";

initSync({
  module: readFileSync(new URL(import.meta.resolve("sorcery-engine-wasm/sorcery_engine_wasm_bg.wasm"))),
});

function card(name) {
  const id = resolveCard(name);
  if (id === undefined) throw new Error(`unknown card: ${name}`);
  return id;
}

const deck = {
  avatar: card("Magician"),
  spellbook: Array(60).fill(card("Grey Wolves")),
  atlas: [],
  collection: [],
};

console.log(
  JSON.stringify({
    decks: [deck, deck],
    references: [null, null],
    seed: 17,
    first_player: 0,
    format: "Constructed",
  }),
);
