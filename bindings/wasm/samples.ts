// Plays seeded matches with the built package and prints what it returned as
// typed constants. tsc then compares real values with types.d.ts.
import { readFileSync } from "node:fs";
import {
  buildDeck,
  initSync,
  Match,
  validateDeck,
  type DeckRow,
  type Player,
} from "./pkg/sorcery_engine_wasm.js";

initSync({ module: readFileSync(new URL("./pkg/sorcery_engine_wasm_bg.wasm", import.meta.url)) });

type Entry = { name: string; type: string };
const catalogue: Entry[] = JSON.parse(
  readFileSync(new URL("../../cards/catalogue.json", import.meta.url), "utf8"),
);

let state = 1;
const random = (below: number) => {
  state = Math.imul(state ^ (state >>> 15), 0x2c1b3c6d) + 0x9e3779b9;
  return ((state ^ (state >>> 13)) >>> 0) % below;
};

const cards = (zone: "Spellbook" | "Atlas", types: string[]) =>
  catalogue.flatMap(({ name, type }) => {
    if (!types.includes(type)) return [];
    // The pile is too small either way. A token or a card without its mark is named.
    const problems = validateDeck("Casual", [{ zone, name, quantity: 1 }]);
    return problems.some((problem) => problem.startsWith(name)) ? [] : [{ zone, name, quantity: 1 }];
  });
const sites = cards("Atlas", ["Site"]);
const spells = cards("Spellbook", ["Minion", "Magic", "Artifact", "Aura"]);
/** Different cards, so that no deck breaks a copy limit. */
function pick(pool: DeckRow[], count: number) {
  const left = [...pool];
  return Array.from({ length: count }, () => left.splice(random(left.length), 1)[0]);
}

/** Distinct values by shape, so that each new field combination appears once. */
const shapes = new Map<string, string>();
function shape(value: unknown): string {
  if (Array.isArray(value)) return `[${[...new Set(value.map(shape))].sort().join()}]`;
  if (value === null || typeof value !== "object") return value === null ? "null" : typeof value;
  const tag = "variant" in value ? String(value.variant) : "type" in value ? String(value.type) : "";
  return `${tag}{${Object.entries(value).map(([key, field]) => `${key}:${shape(field)}`).join()}}`;
}
function keep(type: string, value: unknown) {
  const key = type + shape(value);
  if (!shapes.has(key)) shapes.set(key, `${type} = ${JSON.stringify(value)}`);
}

for (let seed = 0; seed < 60; seed++) {
  const deck = () =>
    buildDeck("Casual", [
      { zone: "Avatar", name: ["Sorcerer", "Geomancer", "Flamecaller", "Battlemage"][random(4)], quantity: 1 },
      ...pick(spells, 60),
      ...pick(sites, 30),
    ]);
  const match = new Match({
    decks: [deck(), deck()],
    seed,
    first_player: (seed % 2) as Player,
    format: "Casual",
  });
  for (let move = 0; move < 120 && match.pendingPlayers().length; move++) {
    const seat = match.pendingPlayers()[0];
    const { revision, view, special, cargo, seat: acting } = match.decision(seat)!;
    const { visible_choices: choices, units, artifacts, auras, sites, players, ...rest } = view;
    for (const action of choices) keep("Action", action);
    for (const option of match.options(seat)) keep("DecisionOption", option);
    for (const unit of units) keep("Observation['units'][0]", unit);
    for (const artifact of artifacts) keep("Observation['artifacts'][0]", artifact);
    for (const aura of auras) keep("Observation['auras'][0]", aura);
    for (const site of sites) keep("Observation['sites'][0]", site);
    for (const player of players) keep("Observation['players'][0]", player);
    keep("Omit<Observation, 'visible_choices' | 'units' | 'artifacts' | 'auras' | 'sites' | 'players'>", rest);
    keep("Omit<Decision, 'view'>", { revision, special, seat: acting, ...(cargo && { cargo }) });
    if (!choices.length) break;
    const { events, ...receipt } = match.submit(seat, { revision, choice: { Visible: random(choices.length) } });
    for (const event of events) keep("Event", event);
    keep("Omit<Receipt, 'events'>", receipt);
  }
  match.free();
}
if (shapes.size < 300) throw Error(`only ${shapes.size} samples`);

console.log('import type { Action, Decision, Event, Observation, Receipt } from "./types";');
console.log('import type { DecisionOption } from "./pkg/sorcery_engine_wasm";');
let index = 0;
for (const sample of shapes.values()) console.log(`export const s${index++}: ${sample};`);
console.error(`${shapes.size} samples`);
