// Plays the opening on a local Worker, restarts it and checks that the match recovers.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const storage = mkdtempSync(join(tmpdir(), "sorcery-match-"));
const port = await new Promise((resolve) => {
  const probe = createServer().listen(0, "127.0.0.1", () => {
    const { port } = probe.address();
    probe.close(() => resolve(port));
  });
});
const host = `127.0.0.1:${port}`;
let worker;

async function start() {
  let log = "";
  const child = spawn(
    process.execPath,
    [here("node_modules/wrangler/bin/wrangler.js"), "dev", "--ip", "127.0.0.1", "--port", String(port), "--persist-to", storage],
    { cwd: here("."), env: { ...process.env, CI: "1", WRANGLER_SEND_METRICS: "false" } },
  );
  worker = child;
  for (const stream of [child.stdout, child.stderr]) stream.on("data", (chunk) => (log += chunk));
  for (let i = 0; i < 120; i++) {
    if (child.exitCode !== null) break;
    const up = await fetch(`http://${host}/`).catch(() => null);
    if (up) return;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error(`Worker did not start:\n${log}`);
}

async function stop() {
  if (!worker || worker.exitCode !== null) return;
  const exited = new Promise((resolve) => worker.once("exit", resolve));
  worker.kill();
  await exited;
}

async function request(path, body) {
  const response = await fetch(`http://${host}${path}`, body === undefined ? {} : { method: "POST", body });
  return { status: response.status, body: await response.json() };
}

async function connect(path) {
  const socket = new WebSocket(`ws://${host}${path}`);
  const messages = [];
  let wake = () => {};
  socket.onmessage = ({ data }) => {
    messages.push(JSON.parse(data));
    wake();
  };
  return {
    close: () => socket.close(),
    send: (message) => socket.send(JSON.stringify(message)),
    async next(type) {
      while (!messages.length) await new Promise((resolve) => (wake = resolve));
      const message = messages.shift();
      assert.equal(message.type, type, JSON.stringify(message));
      return message;
    },
  };
}

const timeout = setTimeout(() => {
  console.error("smoke test timed out");
  worker?.kill();
  process.exit(1);
}, 60_000);

try {
  await start();
  assert.equal((await request("/matches", "{}")).status, 400);

  const config = execFileSync(process.execPath, [here("config.mjs")], { encoding: "utf8" });
  const created = await request("/matches", config);
  assert.equal(created.status, 201, JSON.stringify(created.body));
  const { matchId, seatTokens, pending } = created.body;
  assert.deepEqual(pending, [0, 1]);
  const match = `/matches/${matchId}`;

  const seat0 = await connect(`${match}/ws?token=${seatTokens[0]}`);
  const opening = await seat0.next("sync");
  assert.equal(opening.revision, 0);
  assert(opening.decision.view.visible_choices.length);
  seat0.send({ type: "choices_from", source: { type: "prompt" } });
  assert((await seat0.next("choices")).choices.length);
  seat0.send({ type: "submit", revision: 9, choice: { Visible: 0 } });
  assert.equal((await seat0.next("error")).code, "stale");
  await seat0.next("sync");
  seat0.send({ type: "submit", revision: 0, choice: { Visible: 0 } });
  assert.equal((await seat0.next("sync")).revision, 1);

  const tool = async (name, args) => {
    const call = { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } };
    const { body } = await request(`${match}/mcp?token=${seatTokens[1]}`, JSON.stringify(call));
    assert(body.result, JSON.stringify(body));
    return JSON.parse(body.result.content[0].text);
  };
  assert((await tool("list_choices", { source: { type: "prompt" } })).choices.length);
  assert.equal((await tool("submit_choice", { revision: 1, choice: { Visible: 0 } })).revision, 2);
  seat0.close();

  const before = (await tool("observe_match", {})).view;
  await stop();
  await start();
  const after = await tool("observe_match", {});
  assert.equal(after.revision, 2);
  assert.deepEqual(after.view, before);
  console.log("Worker smoke test passed");
} finally {
  clearTimeout(timeout);
  await stop();
  rmSync(storage, { recursive: true, force: true });
}
