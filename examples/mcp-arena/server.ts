// Local 2-Agent MCP Arena powered by sorcery-engine-wasm + Bun.
// Runs a real per-seat JSON-RPC 2.0 MCP server and pits two independent MCP
// agents against each other while streaming the live Spectator view at http://127.0.0.1:8788/

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import init, {
  WasmSession,
  cardByName,
  validateDeck,
  type JsDeckSpec,
} from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";

const wasmBytes = readFileSync(
  resolve(import.meta.dir, "../../bindings/wasm/pkg/sorcery_engine_wasm_bg.wasm")
);
await init({ module_or_path: wasmBytes });

const TOKENS: [string, string] = ["seat-0-alpha", "seat-1-beta"];
// Build complete card art & name catalog from kairos-printings.tsv so every Sorcery card renders with real art.
const cardCatalog: Record<number, { name: string; art: string }> = {};
{
  const slugByName = new Map<string, string>();
  const lines = readFileSync(
    resolve(import.meta.dir, "../../spec/audit/kairos-printings.tsv"),
    "utf8"
  ).split("\n");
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

const catalogue: Array<{ name: string; type?: string; rarity?: string; elements?: string[] }> =
  JSON.parse(readFileSync(resolve(import.meta.dir, "../../cards/catalogue.json"), "utf8"));

function createMatch() {
  const magician = cardByName("Magician")!;
  const wolves = cardByName("Grey Wolves")!;
  const spellbook = [
    ...SITE_NAMES.flatMap((n) => Array(4).fill(cardByName(n)!)),
    ...Array(36).fill(wolves),
  ];
  const deck = { avatar: magician, spellbook, atlas: [], collection: [] };
  return new WasmSession({
    decks: [deck, deck],
    references: [undefined, undefined],
    seed: Math.floor(Math.random() * 10000),
    first_player: 0,
    format: "Constructed",
  });
}

let registeredDecks: [JsDeckSpec | null, JsDeckSpec | null] = [null, null];
let session: WasmSession | null = null;
const mcpLog: Array<{ ts: string; seat: number; tool: string; summary: string }> = [];

function startIfReady() {
  if (registeredDecks[0] && registeredDecks[1]) {
    session = new WasmSession({
      decks: [registeredDecks[0], registeredDecks[1]],
      references: [undefined, undefined],
      seed: Math.floor(Math.random() * 10000),
      first_player: 0,
      format: "Constructed",
    });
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

  const rpc = (await req.json()) as { id?: number; method: string; params?: any };
  const ok = (result: unknown) => Response.json({ jsonrpc: "2.0", id: rpc.id ?? null, result });
  const err = (code: number, message: string) =>
    Response.json({ jsonrpc: "2.0", id: rpc.id ?? null, error: { code, message } });

  if (rpc.method === "initialize") {
    return ok({
      protocolVersion: "2025-03-26",
      capabilities: { tools: {} },
      serverInfo: { name: "sorcery-mcp-arena", version: "0.1.0" },
    });
  }
  if (rpc.method === "tools/list") {
    return ok({
      tools: [
        { name: "search_cards", description: "Search Sorcery cards by { type, element, rarity, limit }" },
        { name: "register_deck", description: "Register your Constructed deck by card names ({ avatar, spellbook, atlas, collection })" },
        { name: "observe_match", description: "Read seat Observation" },
        { name: "list_choices", description: "List legal Choices" },
        { name: "submit_choice", description: "Submit a Choice" },
        { name: "recent_events", description: "Read viewer-redacted events" },
      ],
    });
  }
  if (rpc.method === "tools/call") {
    const name = String(rpc.params?.name ?? "");
    const args = rpc.params?.arguments ?? {};
    const text = (data: unknown) => ok({ content: [{ type: "text", text: JSON.stringify(data) }] });
    try {
      if (name === "search_cards") {
        const limit = Number(args.limit ?? 20);
        const matches = catalogue
          .filter((c) => (!args.type || c.type === args.type))
          .filter((c) => (!args.rarity || c.rarity === args.rarity))
          .filter((c) => (!args.element || (c.elements ?? []).includes(String(args.element))))
          .slice(0, limit)
          .map((c) => ({ name: c.name, type: c.type, rarity: c.rarity, elements: c.elements ?? [] }));
        logMcp(seat, "search_cards", `${args.type ?? "Any"} (${matches.length} found)`);
        return text({ cards: matches });
      }
      if (name === "register_deck") {
        const avatarName = String(args.avatar ?? "");
        const spellbookNames: string[] = Array.isArray(args.spellbook) ? args.spellbook : [];
        const atlasNames: string[] = Array.isArray(args.atlas) ? args.atlas : [];
        const collectionNames: string[] = Array.isArray(args.collection) ? args.collection : [];

        const rows = [
          { zone: "Avatar" as const, name: avatarName, quantity: 1 },
          ...spellbookNames.map((n) => ({ zone: "Spellbook" as const, name: n, quantity: 1 })),
          ...atlasNames.map((n) => ({ zone: "Atlas" as const, name: n, quantity: 1 })),
          ...collectionNames.map((n) => ({ zone: "Collection" as const, name: n, quantity: 1 })),
        ];
        const violations = validateDeck("Constructed", rows);
        if (violations.length > 0) {
          return err(-32000, `Illegal deck: ${violations.join("; ")}`);
        }
        registeredDecks[seat] = {
          avatar: cardByName(avatarName)!,
          spellbook: spellbookNames.map((n) => cardByName(n)!),
          atlas: atlasNames.map((n) => cardByName(n)!),
          collection: collectionNames.map((n) => cardByName(n)!),
        };
        logMcp(seat, "register_deck", `${avatarName} (${spellbookNames.length}S/${atlasNames.length}A)`);
        startIfReady();
        return text({ ok: true, started: session !== null });
      }
      if (!session) {
        return text({ waiting_for_decks: true, registered: [registeredDecks[0] != null, registeredDecks[1] != null] });
      }
      if (name === "observe_match") {
        return text({
          seat,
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
          revision: dec.revision,
          visible_choices: dec.view.visible_choices,
        });
      }
      if (name === "submit_choice") {
        session.decisionJson(seat);
        session.submitJson(seat, JSON.stringify(args.choice));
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
  const res = await fetch(`http://127.0.0.1:8788/mcp?token=${token}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  const body = (await res.json()) as any;
  if (body.error) throw new Error(body.error.message);
  return body.result;
}

interface AgentMemory {
  lastRev: number;
  oppUnits: number;
  oppSites: number;
  mySites: number;
  strategy: "Tempo" | "Contest" | "Expand";
}

const agentMemory: [AgentMemory, AgentMemory] = [
  { lastRev: 0, oppUnits: 0, oppSites: 0, mySites: 0, strategy: "Tempo" },
  { lastRev: 0, oppUnits: 0, oppSites: 0, mySites: 0, strategy: "Tempo" },
];

async function runAgentTurn(seat: 0 | 1) {
  const token = TOKENS[seat];
  const mem = agentMemory[seat];

  // Read opponent's visible actions via the viewer-redacted `recent_events` MCP tool.
  const evRes = await mcpCall(token, "tools/call", {
    name: "recent_events",
    arguments: { since_revision: mem.lastRev },
  });
  const evData = JSON.parse(evRes.content[0].text);
  mem.lastRev = evData.revision;
  for (const ev of evData.events ?? []) {
    if (ev.type === "zone_move" && ev.to && typeof ev.to === "object" && "realm" in ev.to) {
      const isSite = ev.entity && "site" in ev.entity;
      if (ev.owner !== seat) {
        if (isSite) mem.oppSites++;
        else mem.oppUnits++;
      } else if (isSite) {
        mem.mySites++;
      }
    }
  }

  // Adapt strategy from observed opponent choices.
  mem.strategy =
    mem.oppUnits >= 3 ? "Contest" : mem.oppSites > mem.mySites ? "Expand" : "Tempo";

  const listRes = await mcpCall(token, "tools/call", { name: "list_choices", arguments: {} });
  const data = JSON.parse(listRes.content[0].text);
  if (!data.pending || !data.visible_choices.length) return false;

  const vis: any[] = data.visible_choices;
  const order =
    mem.strategy === "Contest"
      ? ["KeepHand", "AttackUnit", "MoveAndAttack", "Defend", "CastMinion", "AvatarPlaySite", "MoveUnit", "DrawChoice", "EndTurn"]
      : mem.strategy === "Expand"
        ? ["KeepHand", "AvatarPlaySite", "DrawChoice", "CastMinion", "MoveUnit", "AttackUnit", "EndTurn"]
        : ["KeepHand", "AvatarPlaySite", "CastMinion", "MoveAndAttack", "AttackUnit", "MoveUnit", "DrawChoice", "EndTurn"];

  let idx = 0;
  for (const v of order) {
    const found = vis.findIndex((a) => a.variant === v);
    if (found !== -1) { idx = found; break; }
  }
  await mcpCall(token, "tools/call", {
    name: "submit_choice",
    arguments: { choice: { Visible: idx }, label: `${vis[idx].variant} [${mem.strategy}]` },
  });
  return true;
}

const server = Bun.serve({
  port: 8788,
  hostname: "127.0.0.1",
  async fetch(req) {
    const url = new URL(req.url);
    if (req.method === "POST" && url.pathname === "/mcp") return handleMcp(req, url);
    if (req.method === "POST" && url.pathname === "/reset") {
      startIfReady();
      mcpLog.length = 0;
      return Response.json({ ok: true });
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
        agentMemory,
        cardCatalog,
        endpoints: {
          seat0: `http://127.0.0.1:8788/mcp?token=${TOKENS[0]}`,
          seat1: `http://127.0.0.1:8788/mcp?token=${TOKENS[1]}`,
        },
      });
    }
    if (url.pathname === "/fonts/fantaisie-artistique.ttf" || /^\/fonts\/(cinzel|enriqueta-(400|700))\.woff2$/.test(url.pathname)) {
      return new Response(Bun.file(resolve(import.meta.dir, url.pathname.slice(1))));
    }
    if (url.pathname === "/") {
      return new Response(Bun.file(resolve(import.meta.dir, "spectator.html")));
    }
    return new Response("Not found", { status: 404 });
  },
});

console.log(`Sorcery MCP Arena live at http://${server.hostname}:${server.port}/`);
console.log(`  Agent 0 MCP: http://127.0.0.1:8788/mcp?token=${TOKENS[0]}`);
console.log(`  Agent 1 MCP: http://127.0.0.1:8788/mcp?token=${TOKENS[1]}`);

// Each MCP agent connects, discovers Ordinary Sites & Minions via `search_cards`,
// builds a 30-Site Atlas + 60-card Spellbook, and calls `register_deck`.
async function connectAndBuildDeck(seat: 0 | 1, avatar: string, elements: [string, string]) {
  const token = TOKENS[seat];
  await mcpCall(token, "initialize");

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
  await mcpCall(token, "tools/call", {
    name: "register_deck",
    arguments: { avatar, spellbook, atlas, collection: [] },
  });
}

await connectAndBuildDeck(0, "Sorcerer", ["Earth", "Fire"]);
await connectAndBuildDeck(1, "Ironclad", ["Water", "Air"]);
setInterval(async () => {
  try {
    const acted0 = await runAgentTurn(0);
    if (!acted0) await runAgentTurn(1);
  } catch (e) {
    console.error("agent step:", e);
  }
}, 650);
