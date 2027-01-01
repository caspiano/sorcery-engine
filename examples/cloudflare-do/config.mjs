// Prints a match config. Card IDs belong to one engine build, so resolve them from names.
import { readFileSync } from "node:fs";
import { buildDeck, initSync } from "sorcery-engine-wasm";

initSync({
  module: readFileSync(new URL(import.meta.resolve("sorcery-engine-wasm/sorcery_engine_wasm_bg.wasm"))),
});

const deck = buildDeck("Constructed", [
  { zone: "Avatar", name: "Magician", quantity: 1 },
  { zone: "Spellbook", name: "Grey Wolves", quantity: 60 },
]);

console.log(
  JSON.stringify({
    decks: [deck, deck],
    references: [null, null],
    seed: 17,
    first_player: 0,
    format: "Constructed",
  }),
);
