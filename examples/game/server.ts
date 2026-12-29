// Local Sorcery spectator and per-seat MCP server.
import { tools, catalogueTools } from "./mcp";
import { Evolution, type Mode } from "./evolution";
import { modelPlayer, usage, players, type Agent, type Card, type Deck } from "./agents";
import { History, rebuild, type RecordGame } from "./history";
import { Playback } from "./playback";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import init, {
  WasmSession,
  cardByName,
  validateDeck,
  type JsDeckSpec,
  type JsGameConfig,
} from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";

const wasmBytes = readFileSync(
  resolve(import.meta.dir, "../../bindings/wasm/pkg/sorcery_engine_wasm_bg.wasm"),
);
await init({ module_or_path: wasmBytes });

const port = Number(process.env.SORCERY_PORT ?? 8788);
const directory = process.env.SORCERY_HISTORY ?? resolve(import.meta.dir, ".history");
const prompt = readFileSync(resolve(import.meta.dir, "prompt.md"), "utf8");
const TOKENS: [string, string] = ["seat-0-alpha", "seat-1-beta"];
// Build complete card art & name catalog from kairos-printings.tsv so every Sorcery card renders with real art.
const cardCatalog: Record<number, { name: string; art: string }> = {};
{
  const slugByName = new Map<string, string>();
  const lines = readFileSync(resolve(import.meta.dir, "../../spec/audit/kairos-printings.tsv"), "utf8").split(
    "\n",
  );
  for (let i = 1; i < lines.length; i++) {
    const cols = lines[i].split("\t");
    if (cols.length < 6) continue;
    const [, name, , slug, , finish] = cols;
    if (name && slug && !slugByName.has(name) && finish === "Standard") {
      slugByName.set(name, slug);
    }
  }
  for (const [name, slug] of slugByName) {
    const id = cardByName(name);
    if (id != null) {
      cardCatalog[id] = {
        name,
        art: `https://d27a44hjr9gen3.cloudfront.net/cards/${slug}.png`,
      };
    }
  }
}

const catalogue: Card[] = JSON.parse(
  readFileSync(resolve(import.meta.dir, "../../cards/catalogue.json"), "utf8"),
);

function violationsFor({ avatar, spellbook, atlas, collection = [] }: Deck) {
  return validateDeck("Constructed", [
    { zone: "Avatar", name: avatar, quantity: 1 },
    ...spellbook.map((name) => ({ zone: "Spellbook" as const, name, quantity: 1 })),
    ...atlas.map((name) => ({ zone: "Atlas" as const, name, quantity: 1 })),
    ...collection.map((name) => ({ zone: "Collection" as const, name, quantity: 1 })),
  ]);
}
function resolveDeck(deck: Deck): JsDeckSpec {
  const { avatar, spellbook, atlas, collection = [] } = deck;
  const violations = violationsFor(deck);
  if (violations.length) throw Error(violations.join(", "));
  const id = (name: string) => {
    const value = cardByName(name);
    if (value == null) throw Error("Unknown card: " + name);
    return value;
  };
  return {
    avatar: id(avatar),
    spellbook: spellbook.map(id),
    atlas: atlas.map(id),
    collection: collection.map(id),
  };
}

const history = new History(directory);
let game = history.latest();
let past: ReturnType<typeof rebuild> | undefined;
let registeredDecks: [JsDeckSpec | null, JsDeckSpec | null] = [null, null];
let playback = new Playback();
let playerNames: string[] = game?.players.slice() ?? ["Scripted", "Scripted"];
let agents: Agent[] = [];
let lastSeen = [0, 0];
let memory: unknown[][] = [[], []];
let session: WasmSession | null = null;
const mcpLog: Array<{ ts: string; seat: number; tool: string; summary: string }> = [];

function startIfReady() {
  if (registeredDecks[0] && registeredDecks[1]) {
    const config: JsGameConfig = {
      decks: [registeredDecks[0], registeredDecks[1]],

      seed: Math.floor(Math.random() * 10000),
      first_player: 0,
      format: "Constructed" as const,
    };
    const next = new WasmSession(config);
    playback.dispose();
    session?.free();
    playback = new Playback();
    session = next;
    game = {
      id: playback.id,
      config,
      players: playerNames.slice(),
      steps: [],
      started: Date.now(),
      over: false,
      winner: null,
      turn: 0,
      life: [],
    };
    history.save(game, session);
  }
}

function logMcp(seat: number, tool: string, summary: string) {
  mcpLog.unshift({ ts: new Date().toLocaleTimeString(), seat, tool, summary });
  if (mcpLog.length > 60) mcpLog.length = 60;
}

// --- Per-seat Streamable HTTP MCP endpoint ---
async function handleMcp(req: Request, url: URL): Promise<Response> {
  const token = url.searchParams.get("token");
  const seat: 0 | 1 | null = token === TOKENS[0] ? 0 : token === TOKENS[1] ? 1 : null;
  if (seat === null) return Response.json({ error: "unauthorized" }, { status: 401 });

  const rpc = (await req.json()) as { id?: number | string; method: string; params?: any };
  const ok = (result: unknown) => Response.json({ jsonrpc: "2.0", id: rpc.id ?? null, result });
  const err = (code: number, message: string) =>
    Response.json({ jsonrpc: "2.0", id: rpc.id ?? null, error: { code, message } });

  if (typeof rpc.method !== "string") return err(-32600, "Invalid request");
  if (rpc.method.startsWith("notifications/")) return new Response(null, { status: 202 });
  if (rpc.method === "ping") return ok({});
  if (rpc.method === "initialize") {
    return ok({
      protocolVersion: "2025-03-26",
      capabilities: { tools: {}, prompts: {} },
      serverInfo: { name: "sorcery", version: "0.1.0" },
    });
  }
  if (rpc.method === "prompts/list")
    return ok({ prompts: [{ name: "play", description: "Build a Sorcery deck and play one match" }] });
  if (rpc.method === "prompts/get" && rpc.params?.name === "play")
    return ok({ messages: [{ role: "user", content: { type: "text", text: prompt } }] });
  if (rpc.method === "tools/list") return ok({ tools });
  if (rpc.method === "tools/call") {
    const name = String(rpc.params?.name ?? "");
    const args = rpc.params?.arguments ?? {};
    const text = (data: unknown) => ok({ content: [{ type: "text", text: JSON.stringify(data) }] });
    try {
      if (name === "search_cards") {
        const page = definitions.search(args);
        logMcp(seat, name, args.type ?? "Any");
        return text(page);
      }
      if (name === "get_cards") return text(definitions.get(args));
      if (name === "validate_deck") {
        const violations = violationsFor(args);
        return text({ valid: !violations.length, violations });
      }
      if (name === "register_deck") {
        const deck = resolveDeck(args);
        if (busy || (registeredDecks[0] && registeredDecks[1])) {
          run.abort();
          busy = false;
          activity = "";
          registeredDecks = [null, null];
        }
        matchUsage = usage();
        playerNames[seat] = String(args.playerName ?? "External").slice(0, 48);
        registeredDecks[seat] = deck;
        logMcp(seat, "register_deck", args.avatar);
        startIfReady();
        const started = registeredDecks.every(Boolean);
        activity = started ? "" : "Waiting for P" + (1 - seat) + " to register a deck";
        return text({ ok: true, seat, started, match: started ? playback.id : null });
      }
      const waiting = () => registeredDecks.filter(Boolean).length === 1;
      if (name === "observe_match" && args.wait_ms > 0) {
        const until = Date.now() + Math.min(15000, args.wait_ms);
        const original = waiting() ? null : playback.id;
        while (Date.now() < until && !req.signal.aborted) {
          if (
            !waiting() &&
            session &&
            (game.over || session.pendingPlayers().includes(seat) || (original && original !== playback.id))
          )
            break;
          await Bun.sleep(150);
        }
      }
      if (!session || waiting()) {
        return text({
          seat,
          waiting_for_decks: true,
          registered: [registeredDecks[0] != null, registeredDecks[1] != null],
        });
      }
      if (name === "observe_match") {
        return text({
          seat,
          match: playback.id,
          revision: Number(session.revision()),
          pending: Array.from(session.pendingPlayers()),
          view: JSON.parse(session.observeJson(seat)),
        });
      }
      if (name === "list_choices") {
        const raw = session.decisionJson(seat);
        if (!raw) return text({ pending: false, visible_choices: [] });
        const dec = JSON.parse(raw);
        return text({
          pending: true,
          match: playback.id,
          revision: dec.revision,
          visible_choices: dec.view.visible_choices,
        });
      }
      if (name === "submit_choice") {
        if (args.match !== playback.id) return err(-32000, "Match changed");
        if (args.revision !== Number(session.revision())) return err(-32000, "Stale revision");
        if (!Number.isSafeInteger(args.choice?.Visible) || args.choice.Visible < 0)
          throw Error("Expected a zero-based Visible index");
        playback.submit(session, seat, args.choice);
        game.steps.push({ viewer: seat, choice: args.choice });
        history.save(game, session);
        logMcp(seat, "submit_choice", String(args.label ?? JSON.stringify(args.choice)));
        return text({ ok: true, revision: Number(session.revision()) });
      }
      if (name === "recent_events") {
        const since = BigInt(Number(args.since_revision ?? 0));
        return text({
          revision: Number(session.revision()),
          events: JSON.parse(session.eventsSinceJson(seat, since)),
        });
      }
      return err(-32601, `Unknown tool: ${name}`);
    } catch (e) {
      return err(-32000, String(e));
    }
  }
  return err(-32601, `Unknown method: ${rpc.method}`);
}

// --- Two independent MCP Agents talking ONLY over HTTP JSON-RPC 2.0 ---
async function mcpCall(token: string, method: string, params?: unknown) {
  const res = await fetch(`http://127.0.0.1:${port}/mcp?token=${token}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  const body = (await res.json()) as any;
  if (body.error) throw new Error(body.error.message);
  return body.result;
}

const cards = new Map<number, Card>();
for (const card of catalogue) {
  const id = cardByName(card.name);
  if (id != null) {
    cards.set(id, card);
    cardCatalog[id] ??= { name: card.name, art: "" };
  }
}
const definitions = catalogueTools(cards);
const evolution = new Evolution(history, cards, resolve(directory, "evolution"));
let matchUsage = usage();
let run = new AbortController();
let activity = "";
let busy = false;

async function turn(seat: 0 | 1, signal: AbortSignal) {
  const token = TOKENS[seat];
  const result = await mcpCall(token, "tools/call", { name: "observe_match" });
  const { revision, view } = JSON.parse(result.content[0].text);
  if (!view || !view.visible_choices.length) throw Error("No visible choices for P" + seat);
  const { visible_choices: choices, ...position } = view;
  const recent = await mcpCall(token, "tools/call", {
    name: "recent_events",
    arguments: { since_revision: lastSeen[seat] },
  });
  const events = JSON.parse(recent.content[0].text).events;
  signal.throwIfAborted();
  const definitions = Object.fromEntries(
    [
      ...view.hand,
      ...[...view.sites, ...view.units, ...view.auras, ...view.artifacts].filter(Boolean).map((c) => c.card),
    ].map((id) => [id, cards.get(id)]),
  );
  const agent = agents[seat];
  activity = "P" + seat + " choosing";
  const index =
    choices.length === 1
      ? 0
      : await agent.choose(
          {
            seat,
            view: position,
            choices,
            cards: definitions,
            events: [...memory[seat], ...events].slice(-32),
          },
          signal,
        );
  signal.throwIfAborted();
  if (!Number.isInteger(index) || !choices[index]) throw Error("Invalid move from P" + seat);
  await mcpCall(token, "tools/call", {
    name: "submit_choice",
    arguments: { choice: { Visible: index }, revision, match: playback.id, label: choices[index].variant },
  });
  signal.throwIfAborted();
  lastSeen[seat] = revision;
  memory[seat] = [...memory[seat], ...events].slice(-32);
}

async function battle(signal: AbortSignal) {
  try {
    while (!signal.aborted && session) {
      const seat = session.pendingPlayers()[0] as 0 | 1 | undefined;
      if (seat == null) break;
      await turn(seat, signal);
      if (agents[seat].name === "Scripted") await Bun.sleep(650);
    }
    if (!signal.aborted) activity = "";
  } catch (error) {
    if (!signal.aborted) activity = "Stopped · " + String(error).slice(0, 140);
  } finally {
    if (!signal.aborted) busy = false;
  }
}

async function newMatch(kinds: string[], tested?: [JsDeckSpec, JsDeckSpec]) {
  run.abort();
  run = new AbortController();
  const { signal } = run;
  busy = true;
  activity = "Building decks";
  try {
    matchUsage = usage();
    const pair = kinds.map((k) => (k === "modelPlayer" ? modelPlayer(matchUsage) : players[k]()));
    const decks =
      tested ??
      (await Promise.all(
        pair.map(async (agent, i) => {
          const previous = history
            .summaries(cardCatalog)
            .filter((g) => g.over && displayName(g.players[i]) === agent.name)
            .slice(0, 8)
            .map((g) => ({
              avatar: g.avatars[i],
              opponent: g.avatars[1 - i],
              turns: g.turn,
              result: g.winner == null ? "draw" : g.winner === i ? "win" : "loss",
              finalLife: g.life[i],
            }));
          const deck = agent.build
            ? await agent.build(catalogue, signal, previous)
            : await starter(i as 0 | 1);
          return resolveDeck(deck);
        }),
      ));
    signal.throwIfAborted();
    agents = pair;
    playerNames = pair.map((p) => p.name);
    registeredDecks = [decks[0], decks[1]];
    lastSeen = [0, 0];
    memory = [[], []];
    mcpLog.length = 0;
    startIfReady();
    void battle(signal);
  } catch (error) {
    if (!signal.aborted) {
      run.abort();
      busy = false;
      activity = "Deck error · " + String(error).slice(0, 160);
    }
  }
}

function displayName(name: string) {
  return /^GPT-.* · Low$/i.test(name) ? "Model player" : name;
}
const server = Bun.serve({
  port,
  idleTimeout: 30,
  hostname: "127.0.0.1",
  async fetch(req) {
    const url = new URL(req.url);
    if (req.method === "POST" && req.headers.has("origin") && req.headers.get("origin") !== url.origin) {
      return new Response("Local clients only", { status: 403 });
    }
    if (url.pathname === "/mcp")
      return req.method === "POST"
        ? handleMcp(req, url)
        : new Response(null, { status: 405, headers: { Allow: "POST" } });
    if (url.pathname === "/connect")
      return Response.json({
        prompt,
        endpoints: TOKENS.map((token) => `http://127.0.0.1:${port}/mcp?token=${token}`),
      });
    if (url.pathname === "/theme.css") return new Response(Bun.file(resolve(import.meta.dir, "theme.css")));
    if (url.pathname === "/lab") return new Response(Bun.file(resolve(import.meta.dir, "lab.html")));
    if (url.pathname === "/evolution" && req.method === "GET") {
      return Response.json({ ...evolution.state(), api: !!process.env.OPENAI_API_KEY, busy });
    }
    if (url.pathname === "/decks") {
      const source = url.searchParams.get("source") ?? "";
      const saved = history.get(source);
      if (!saved?.over) return new Response("No completed game", { status: 404 });
      const mode = url.searchParams.get("mode");
      try {
        return Response.json(mode ? evolution.decks(source, mode as Mode) : saved.config.decks);
      } catch {
        return new Response("No tested decks", { status: 404 });
      }
    }
    if (req.method === "POST" && ["/reset", "/stop", "/evolution", "/cancel"].includes(url.pathname)) {
      if (req.headers.get("origin") !== url.origin || url.hostname !== "127.0.0.1") {
        return new Response("Local browser required", { status: 403 });
      }
      if (url.pathname === "/cancel") {
        evolution.stop();
        return Response.json({ ok: true });
      }
      if (url.pathname === "/evolution") {
        const { source, mode, generations, pairs } = await req.json().catch(() => ({}));
        if (busy || evolution.progress.running)
          return new Response("A run is already active", { status: 409 });
        if (mode !== "local" && !process.env.OPENAI_API_KEY)
          return new Response("API key unavailable", { status: 400 });
        if (
          !history.get(source)?.over ||
          history.get(source)?.benchmark ||
          !["local", "advisor", "modelPlayer"].includes(mode) ||
          ![generations, pairs].every((n) => Number.isInteger(n) && n >= 1 && n <= 10)
        )
          return new Response("Invalid experiment settings", { status: 400 });
        void evolution.run(source, mode, generations, pairs);
        return Response.json(evolution.progress);
      }
      if (url.pathname === "/stop") {
        run.abort();
        busy = false;
        activity = "Stopped";
      } else {
        if (evolution.progress.running) return new Response("Stop the experiment first", { status: 409 });
        const { kinds, source, mode } = await req.json().catch(() => ({}));
        if (!Array.isArray(kinds) || kinds.length !== 2 || kinds.some((k) => !Object.hasOwn(players, k))) {
          return new Response("Unknown players", { status: 400 });
        }
        if (kinds.includes("modelPlayer") && !process.env.OPENAI_API_KEY) {
          return new Response("Set OPENAI_API_KEY on the server", { status: 400 });
        }
        try {
          void newMatch(kinds, source ? evolution.decks(source, mode) : undefined);
        } catch {
          return new Response("Decks unavailable", { status: 400 });
        }
      }
      return Response.json({ activity, busy });
    }
    if (url.pathname === "/activity")
      return Response.json({
        activity,
        busy,
        usage: matchUsage,
        api: !!process.env.OPENAI_API_KEY,
        match: game?.id,
        latest: game?.steps.length,
      });
    if (url.pathname === "/history")
      return Response.json(
        history.summaries(cardCatalog).map((g) => ({ ...g, players: g.players.map(displayName) })),
      );
    if (url.pathname === "/players")
      return Response.json(
        (history.get(url.searchParams.get("game") ?? game?.id ?? "")?.players ?? playerNames).map(
          displayName,
        ),
      );
    if (url.pathname === "/catalog") return Response.json(cardCatalog);
    const cardPath = /^\/catalog\/(\d+)$/.exec(url.pathname);
    if (cardPath) {
      const card = cards.get(Number(cardPath[1]));
      return card ? Response.json(card) : new Response("Unknown card", { status: 404 });
    }
    if (url.pathname === "/playback") {
      const id = url.searchParams.get("game");
      if (id && id !== game?.id) {
        const saved = history.get(id);
        if (!saved) return new Response("Unknown game", { status: 404 });
        if (past?.playback.id !== id) {
          past?.playback.dispose();
          past?.session.free();
          past = rebuild(saved);
        }
        return past.playback.read(past.session, url.searchParams);
      }
      return session ? playback.read(session, url.searchParams) : Response.json({ view: null });
    }
    if (url.pathname === "/state") {
      if (!session) {
        return Response.json({ revision: 0, pending: [], view: null, events: [], mcpLog, cardCatalog });
      }
      return Response.json({
        revision: Number(session.revision()),
        pending: Array.from(session.pendingPlayers()),
        view: JSON.parse(session.observeJson(255)),
        events: JSON.parse(session.eventsSinceJson(255, 0n)).slice(-40).reverse(),
        mcpLog,
        playerNames,
        cardCatalog,
        endpoints: {
          seat0: `http://127.0.0.1:${port}/mcp?token=${TOKENS[0]}`,
          seat1: `http://127.0.0.1:${port}/mcp?token=${TOKENS[1]}`,
        },
      });
    }
    if (
      url.pathname === "/fonts/fantaisie-artistique.ttf" ||
      /^\/fonts\/(cinzel|enriqueta-(400|700))\.woff2$/.test(url.pathname)
    ) {
      return new Response(Bun.file(resolve(import.meta.dir, url.pathname.slice(1))));
    }
    if (url.pathname === "/") {
      return new Response(Bun.file(resolve(import.meta.dir, "spectator.html")));
    }
    return new Response("Not found", { status: 404 });
  },
});

console.log(`Sorcery live at http://${server.hostname}:${server.port}/`);
console.log(`  Agent 0 MCP: http://127.0.0.1:${port}/mcp?token=${TOKENS[0]}`);
console.log(`  Agent 1 MCP: http://127.0.0.1:${port}/mcp?token=${TOKENS[1]}`);

async function starter(seat: 0 | 1) {
  const token = TOKENS[seat];
  const avatar = seat === 0 ? "Sorcerer" : "Ironclad";
  const elements = seat === 0 ? ["Earth", "Fire"] : ["Water", "Air"];
  const seen = new Set<string>();
  const atlas: string[] = [];
  for (const el of elements) {
    const res = await mcpCall(token, "tools/call", {
      name: "search_cards",
      arguments: { type: "Site", element: el, rarity: "Ordinary", limit: 6 },
    });
    for (const c of JSON.parse(res.content[0].text).cards) {
      if (seen.has(c.name)) continue;
      seen.add(c.name);
      for (let k = 0; k < 4 && atlas.length < 30; k++) atlas.push(c.name);
    }
  }
  const spellbook: string[] = [];
  for (const el of elements) {
    const res = await mcpCall(token, "tools/call", {
      name: "search_cards",
      arguments: { type: "Minion", element: el, rarity: "Ordinary", limit: 12 },
    });
    for (const c of JSON.parse(res.content[0].text).cards) {
      if (seen.has(c.name)) continue;
      seen.add(c.name);
      for (let k = 0; k < 4 && spellbook.length < 60; k++) spellbook.push(c.name);
    }
  }
  return { avatar, spellbook, atlas, collection: [] };
}

if (game) {
  ({ session, playback } = rebuild(game));
  history.save(game, session);
} else {
  await newMatch(["scripted", "scripted"]);
}
