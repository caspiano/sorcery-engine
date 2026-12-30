import { decisionDetail } from "./decisions";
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

test("damage options and timeline describe the same hit even after the target leaves", async () => {
  const view = {
    turn: 3,
    units: [{ id: 4, card: cardByName("Sorcerer") }, { id: 7, card: cardByName("Sir Gawain") }],
    artifacts: [], auras: [], sites: [], players: [], collection: [], stolen_spells: [], hand: [],
    damage_redirect: { recipient: 4, amount: 3 },
    visible_choices: [
      { variant: "ChooseDamageRedirect", fields: { from: 4, choice: { Printed: { unit_id: 7 } } } },
      { variant: "ChooseDamageRedirect", fields: { from: 4, choice: null } },
    ],
  };
  let revision = 0;
  const session = {
    revision: () => revision,
    forkForStudy: () => session,
    free() {},
    pendingPlayers: () => revision ? [] : [1],
    observeJson: () => "{}",
    decisionJson: () => JSON.stringify({ view }),
    choicesFrom: () => "[]",
    submitWithReceiptJson() {
      view.units.pop();
      return JSON.stringify({ revision: ++revision, events: [] });
    },
  } as unknown as WasmSession;
  const playback = new Playback();
  const read = () => playback.read(session, new URLSearchParams()).json();
  const [redirect, keep] = (await read()).legalOptions[0].choices;
  expect(redirect.detail).toBe("3 damage from Sorcerer #4 → Sir Gawain #7");
  expect(keep.detail).toBe("Keep 3 damage on Sorcerer #4");
  playback.submit(session, 1, { Visible: 0 });
  expect((await read()).steps[0].action).toEqual(redirect);
  playback.dispose();
});

test("damage effects distinguish equipment, order and the recipient", () => {
  const view = {
    units: [{ id: 0, card: cardByName("Sorcerer")! }],
    artifacts: [{ id: 9, card: cardByName("Golden Harp")! }],
  };
  expect(decisionDetail(view, 0, "ChooseDamageModifier", {
    unit_id: 0, modifier: { Artifact: { artifact_id: 9 } },
  })).toBe("Golden Harp #9 → Sorcerer #0");
  expect(decisionDetail(view, 0, "ChooseDamagePrevention", {
    unit_id: 0, effect: "Ward",
  })).toBe("Ward · Sorcerer #0");
});

test("random labels follow offered indices, including blind and nonconsecutive outcomes", () => {
  const view = {
    units: [], artifacts: [],
    random: {
      source: cardByName("Pith Imp")!,
      options: [{ selection: { BlindSpell: { ordinal: 2 } } }],
    },
    hand: [cardByName("Lightning Bolt")],
  };
  const action = "ChooseRandomOutcome";
  expect(decisionDetail(view, 0, action, { outcome: 2 })).toBe("Pith Imp · Hidden spell #3");
  const random = {
    source: cardByName("Salmon of Knowledge")!,
    options: [3, 18].map(face => ({ selection: { DieFace: { face, sides: 20 } } })),
  };
  expect(decisionDetail({ ...view, random }, 1, action, { outcome: 17 })).toBe("Salmon of Knowledge · 18 on d20");
});
