import { test, expect } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import init, { cardByName } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import { History, rebuild } from "./history";
import { Evolution, promote } from "./evolution";
import { trial, type Cards } from "./trial";

await init({
  module_or_path: await Bun.file(
    new URL("../../bindings/wasm/pkg/sorcery_engine_wasm_bg.wasm", import.meta.url),
  ).arrayBuffer(),
});
test("promotion needs an improvement without a regression or a missing result", () => {
  const tie = { wins: 1, losses: 1, draws: 0, incomplete: 0, points: 1 };
  const win = { ...tie, wins: 2, losses: 0, points: 2 };
  expect(promote(tie, tie, tie)).toBe(false);
  expect(promote(tie, win, tie)).toBe(true);
  expect(promote(tie, tie, win)).toBe(true);
  expect(promote(win, tie, win)).toBe(false);
  expect(promote(tie, win, { ...tie, incomplete: 1 })).toBe(false);
  expect(promote(tie, win, { ...tie, wins: 0 })).toBe(false);
});

test("paired trials persist lineage, support replays and leave competitive history alone", async () => {
  const dir = mkdtempSync(join(tmpdir(), "sorcery-evo-"));
  try {
    const catalogue = await Bun.file(new URL("../../cards/catalogue.json", import.meta.url)).json();
    const cards: Cards = new Map();
    for (const card of catalogue) {
      const id = cardByName(card.name);
      if (id != null) cards.set(id, card);
    }
    const deck = {
      avatar: cardByName("Sorcerer")!,
      spellbook: Array(60).fill(cardByName("Grey Wolves")),
      atlas: [
        "Autumn Bloom",
        "Blessed Village",
        "Common Village",
        "Hillside Chapel",
        "Humble Village",
        "Hunter's Lodge",
        "Valley",
        "Simple Village",
      ]
        .flatMap((n) => Array(4).fill(cardByName(n)))
        .slice(0, 30),
      collection: [],
    };
    const { game } = await trial(
      { decks: [deck, deck], format: "Constructed", first_player: 0, seed: 17 },
      cards,
      new AbortController().signal,
    );
    expect(game.over).toBe(true);
    const saved = JSON.stringify(game.config);
    const history = new History(dir);
    history.persist(game);
    const evolution = new Evolution(history, cards, join(dir, "runs"));
    await evolution.run(game.id, "local", 1, 1);
    expect(evolution.progress.message).toBe("Complete");
    const round = evolution.state().series[0].rounds[0];
    expect(round.games).toHaveLength(14);
    expect(round.games.map((g) => g.first)).toEqual(Array(7).fill([0, 1]).flat());
    expect(new Set(round.games.map((g) => g.seed)).size).toBe(1);
    expect(JSON.stringify(game.config)).toBe(saved);
    const reopened = new History(dir);
    expect(reopened.all().map((g) => g.id)).toEqual([game.id]);
    const archived = reopened.get(round.games[4].id)!;
    const restored = rebuild(archived);
    try {
      expect(Number(restored.session.revision())).toBe(archived.steps.length);
    } finally {
      restored.session.free();
      restored.playback.dispose();
    }
    const next = new Evolution(reopened, cards, join(dir, "runs"));
    await next.run(game.id, "local", 1, 1);
    expect(next.state().series[0].rounds[1].number).toBe(2);
    expect(next.state().series[0].rounds[1].seats[0].parent).toBe(round.seats[0].adopted ? 1 : 0);
    expect(next.progress.usage.requests).toBe(0);
    const running = next.run(game.id, "local", 1, 1);
    next.stop();
    await running;
    expect(next.state().series[0].rounds).toHaveLength(2);
  } finally {
    rmSync(dir, { recursive: true });
  }
}, 60_000);
