import { expect, test } from "bun:test";
import init, { cardByName, WasmSession } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
import { Playback } from "./playback";

const wasm = Bun.file(new URL("../../bindings/wasm/pkg/sorcery_engine_wasm_bg.wasm", import.meta.url));
await init({ module_or_path: await wasm.arrayBuffer() });

test("past choices and preview effects agree across checkpoints without changing the live game", async () => {
  const deck = {
    avatar: cardByName("Sorcerer")!,
    spellbook: Array(60).fill(cardByName("Grey Wolves")),
    atlas: [
      "Accursed Desert",
      "Accursed Tower",
      "Algae Bloom",
      "Arid Desert",
      "Autumn Bloom",
      "Autumn River",
      "Blessed Village",
      "Blessed Well",
    ]
      .flatMap((name) => Array(4).fill(cardByName(name)))
      .slice(0, 30),
    collection: [],
  };
  const session = new WasmSession({
    decks: [deck, deck],
    references: [undefined, undefined],
    seed: 17,
    first_player: 0,
    format: "Constructed",
  });
  const playback = new Playback();
  const read = (query = "") => playback.read(session, new URLSearchParams(query)).json();
  try {
    const boards = [];
    for (let i = 0; i < 20; i++) {
      const frame = await read();
      boards.push(frame.view);
      const { seat, choices } = frame.legalOptions[0];
      const end = choices.findIndex((c: { variant: string }) => c.variant === "EndTurn");
      playback.submit(session, seat, { Visible: Math.max(0, end) });
    }
    const live = await read();
    for (const revision of [0, 15, 16, 19]) {
      const past = await read("revision=" + revision);
      expect(past.view).toEqual(boards[revision]);
      const { viewer, choice, events } = live.steps[revision];
      const preview = await read(`revision=${revision}&seat=${viewer}&preview=${choice.Visible}`);
      expect(preview.events).toEqual(events);
    }
    expect(await read()).toEqual(live);
    expect((await read("match=previous")).expired).toBe(true);
  } finally {
    playback.dispose();
    session.free();
  }
});

test("restart restores distinct match positions and excludes private cards from summaries", async () => {
  const { History, rebuild } = await import("./history");
  const { mkdtempSync, rmSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const directory = mkdtempSync(tmpdir() + "/sorcery-history-");
  const deck = {
    avatar: cardByName("Magician")!,
    spellbook: Array(60).fill(cardByName("Grey Wolves")),
    atlas: [],
    collection: [],
  };
  try {
    const store = new History(directory);
    for (const seed of [3, 4]) {
      const game: import("./history").RecordGame = {
        id: "game-" + seed,
        started: seed,
        players: ["Alpha", "Beta"],
        config: { decks: [deck, deck], seed, first_player: 0, format: "Constructed" },
        steps: [],
        turn: 0,
        winner: null,
        over: false,
        life: [],
      };
      const { session, playback } = rebuild(game);
      try {
        const choice = { Visible: 0 };
        playback.submit(session, 0, choice);
        game.steps.push({ viewer: 0, choice });
        store.save(game, session);
      } finally {
        playback.dispose();
        session.free();
      }
    }
    const reopened = new History(directory);
    expect(reopened.latest().id).toBe("game-4");
    const previous = rebuild(reopened.get("game-3")!);
    try {
      expect(previous.session.revision()).toBe(1n);
      expect(previous.playback.id).toBe("game-3");
      expect(reopened.latest().id).toBe("game-4");
      const summaries = reopened.summaries({});
      expect(summaries).toHaveLength(2);
      expect(summaries[0]).not.toHaveProperty("config");
      expect(summaries[0]).not.toHaveProperty("steps");
    } finally {
      previous.playback.dispose();
      previous.session.free();
    }
  } finally {
    rmSync(directory, { recursive: true });
  }
});
