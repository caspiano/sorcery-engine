import { DurableObject } from "cloudflare:workers";
import { initSync, WasmSession, type JsChoiceSource, type JsGameConfig } from "sorcery-engine-wasm";
import wasm from "sorcery-engine-wasm/sorcery_engine_wasm_bg.wasm";

initSync({ module: wasm });

const SPECTATOR_SEAT = 255;

type SeatRole = 0 | 1 | typeof SPECTATOR_SEAT;

type ClientMessage =
  | { type: "submit"; revision: number; choice: unknown }
  | { type: "choices_from"; source: JsChoiceSource }
  | { type: "ping" };

/**
 * Authoritative single-writer match room backed by `sorcery-engine-wasm`.
 *
 * Uses Cloudflare's WebSocket Hibernation API so idle matches accrue 0 GB-s
 * compute duration while keeping player and spectator connections open.
 */
export class MatchRoom extends DurableObject {
  private session: WasmSession | null = null;
  private seatTokens: [string, string] | null = null;

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);

    if (request.method === "POST" && url.pathname === "/start") {
      return this.handleStart(request);
    }

    if (request.method === "GET" && url.pathname === "/status") {
      await this.ensureLoaded();
      if (!this.session) {
        return Response.json({ error: "match_not_started" }, { status: 404 });
      }
      return Response.json({
        revision: Number(this.session.revision()),
        pending: Array.from(this.session.pendingPlayers()),
      });
    }

    if (request.method === "POST" && url.pathname === "/mcp") {
      return this.handleMcp(request, url);
    }

    if (url.pathname === "/ws" && request.headers.get("Upgrade") === "websocket") {
      return this.handleWebSocketUpgrade(url);
    }

    return Response.json({ error: "not_found" }, { status: 404 });
  }

  private async handleStart(request: Request): Promise<Response> {
    const existing = await this.ctx.storage.get<string>("config");
    if (existing) {
      return Response.json({ error: "already_started" }, { status: 409 });
    }

    const configJson = await request.text();
    let session: WasmSession;
    try {
      session = new WasmSession(JSON.parse(configJson) as JsGameConfig);
    } catch (err) {
      return Response.json(
        { error: "invalid_config", message: String(err) },
        { status: 400 }
      );
    }

    const tokens: [string, string] = [crypto.randomUUID(), crypto.randomUUID()];
    this.session = session;
    this.seatTokens = tokens;

    await this.ctx.storage.put({
      config: configJson,
      tokens,
    });
    this.ensureSchema();

    return Response.json({
      revision: Number(session.revision()),
      pending: Array.from(session.pendingPlayers()),
      seatTokens: tokens,
    });
  }

  private async handleWebSocketUpgrade(url: URL): Promise<Response> {
    await this.ensureLoaded();
    if (!this.session || !this.seatTokens) {
      return Response.json({ error: "match_not_started" }, { status: 404 });
    }

    const token = url.searchParams.get("token");
    const role: SeatRole =
      token === this.seatTokens[0]
        ? 0
        : token === this.seatTokens[1]
          ? 1
          : SPECTATOR_SEAT;

    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);

    // Tag the socket with its authenticated role so hibernation preserves it.
    this.ctx.acceptWebSocket(server, [`seat:${role}`]);
    this.sendSync(server, role, 0);

    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws: WebSocket, raw: string | ArrayBuffer): Promise<void> {
    if (typeof raw !== "string") return;

    let msg: ClientMessage;
    try {
      msg = JSON.parse(raw) as ClientMessage;
    } catch {
      this.sendError(ws, "invalid_json", "Message must be valid JSON");
      return;
    }

    if (msg.type === "ping") {
      ws.send(JSON.stringify({ type: "pong" }));
      return;
    }

    await this.ensureLoaded();
    if (!this.session) {
      this.sendError(ws, "match_not_started", "Match has not started");
      return;
    }

    const role = this.socketRole(ws);

    if (msg.type === "choices_from") {
      if (role !== 0 && role !== 1) {
        this.sendError(ws, "forbidden", "Spectators cannot query choices");
        return;
      }
      try {
        // Ensure a cached decision exists for this seat before querying choices.
        this.session.decisionJson(role);
        const choicesJson = this.session.choicesFrom(role, msg.source);
        ws.send(
          JSON.stringify({
            type: "choices",
            source: msg.source,
            choices: JSON.parse(choicesJson),
          })
        );
      } catch (err) {
        this.sendError(ws, "invalid_source", String(err));
      }
      return;
    }

    if (msg.type === "submit") {
      if (role !== 0 && role !== 1) {
        this.sendError(ws, "forbidden", "Spectators cannot submit replies");
        return;
      }
      const currentRev = Number(this.session.revision());
      if (msg.revision !== currentRev) {
        this.sendError(ws, "stale_revision", `Expected revision ${currentRev}`);
        this.sendSync(ws, role, currentRev);
        return;
      }

      const choiceJson = JSON.stringify(msg.choice);
      try {
        // Ensure the cached decision is current for this seat before submitting.
        this.session.decisionJson(role);
        this.session.submitJson(role, choiceJson);
      } catch (err) {
        this.sendError(ws, "rejected", String(err));
        return;
      }

      this.ensureSchema();
      this.ctx.storage.sql.exec(
        "INSERT INTO steps (rev, seat, choice_json) VALUES (?, ?, ?)",
        Number(this.session.revision()),
        role,
        choiceJson
      );

      this.broadcastSync(currentRev);
    }
  }

  async webSocketClose(ws: WebSocket): Promise<void> {
    ws.close(1000, "closed");
  }

  private socketRole(ws: WebSocket): SeatRole {
    const tag = this.ctx.getTags(ws)[0] ?? `seat:${SPECTATOR_SEAT}`;
    const parsed = Number(tag.split(":")[1]);
    return parsed === 0 || parsed === 1 ? parsed : SPECTATOR_SEAT;
  }

  private ensureSchema(): void {
    this.ctx.storage.sql.exec(
      "CREATE TABLE IF NOT EXISTS steps (rev INTEGER PRIMARY KEY, seat INTEGER NOT NULL, choice_json TEXT NOT NULL)"
    );
  }

  private broadcastSync(sinceRev: number): void {
    let cachedSpectatorPayload: string | null = null;
    for (const ws of this.ctx.getWebSockets()) {
      const role = this.socketRole(ws);
      if (role === SPECTATOR_SEAT) {
        cachedSpectatorPayload ??= this.buildSyncPayload(SPECTATOR_SEAT, sinceRev);
        if (cachedSpectatorPayload) ws.send(cachedSpectatorPayload);
      } else {
        this.sendSync(ws, role, sinceRev);
      }
    }
  }

  private buildSyncPayload(role: SeatRole, sinceRev: number): string | null {
    if (!this.session) return null;
    const revision = Number(this.session.revision());
    const pending: number[] = Array.from(this.session.pendingPlayers());
    const view = JSON.parse(this.session.observeJson(role));
    const events = JSON.parse(this.session.eventsSinceJson(role, BigInt(sinceRev)));
    const decisionRaw =
      role === 0 || role === 1 ? this.session.decisionJson(role) : null;

    return JSON.stringify({
      type: "sync",
      revision,
      role: role === SPECTATOR_SEAT ? "spectator" : role,
      pending,
      view,
      decision: decisionRaw ? JSON.parse(decisionRaw) : null,
      events,
    });
  }

  private sendSync(ws: WebSocket, role: SeatRole, sinceRev: number): void {
    const payload = this.buildSyncPayload(role, sinceRev);
    if (payload) ws.send(payload);
  }

  private sendError(ws: WebSocket, code: string, message: string): void {
    ws.send(JSON.stringify({ type: "error", code, message }));
  }

  private async handleMcp(request: Request, url: URL): Promise<Response> {
    await this.ensureLoaded();
    if (!this.session || !this.seatTokens) {
      return Response.json({ error: "match_not_started" }, { status: 404 });
    }
    const token = url.searchParams.get("token");
    const seat: 0 | 1 | null =
      token === this.seatTokens[0] ? 0 : token === this.seatTokens[1] ? 1 : null;
    if (seat === null) {
      return Response.json({ error: "unauthorized" }, { status: 401 });
    }

    const rpc = await request.json<{
      id?: string | number | null;
      method: string;
      params?: Record<string, unknown>;
    }>();
    const ok = (result: unknown) =>
      Response.json({ jsonrpc: "2.0", id: rpc.id ?? null, result });
    const err = (code: number, message: string) =>
      Response.json({ jsonrpc: "2.0", id: rpc.id ?? null, error: { code, message } });

    if (rpc.method === "initialize") {
      return ok({
        protocolVersion: "2025-03-26",
        capabilities: { tools: {} },
        serverInfo: { name: "sorcery-engine-match", version: "0.1.0" },
      });
    }

    if (rpc.method === "tools/list") {
      return ok({
        tools: [
          {
            name: "observe_match",
            description: "Return your seat's current Observation, revision, and pending seats.",
            inputSchema: { type: "object", properties: {} },
          },
          {
            name: "list_choices",
            description: "Return legal choices for your seat (optionally filtered by ChoiceSource).",
            inputSchema: {
              type: "object",
              properties: { source: { type: "object" } },
            },
          },
          {
            name: "submit_choice",
            description: "Submit a legal Choice for your seat and broadcast the update.",
            inputSchema: {
              type: "object",
              properties: { choice: { type: "object" } },
              required: ["choice"],
            },
          },
          {
            name: "recent_events",
            description: "Return viewer-redacted events emitted after since_revision.",
            inputSchema: {
              type: "object",
              properties: { since_revision: { type: "number" } },
            },
          },
        ],
      });
    }

    if (rpc.method === "tools/call") {
      const name = String(rpc.params?.name ?? "");
      const args = (rpc.params?.arguments ?? {}) as Record<string, unknown>;
      const text = (data: unknown) =>
        ok({ content: [{ type: "text", text: JSON.stringify(data) }] });

      try {
        if (name === "observe_match") {
          return text({
            seat,
            revision: Number(this.session.revision()),
            pending: Array.from(this.session.pendingPlayers()),
            view: JSON.parse(this.session.observeJson(seat)),
          });
        }
        if (name === "list_choices") {
          const decRaw = this.session.decisionJson(seat);
          if (!decRaw) return text({ pending: false, choices: [] });
          if (args.source) {
            const choices = JSON.parse(
              this.session.choicesFrom(seat, args.source as JsChoiceSource)
            );
            return text({ pending: true, choices });
          }
          const dec = JSON.parse(decRaw);
          return text({
            pending: true,
            revision: dec.revision,
            visible_choices: dec.view.visible_choices,
            special_choices: dec.special,
          });
        }
        if (name === "submit_choice") {
          const prevRev = Number(this.session.revision());
          const choiceJson = JSON.stringify(args.choice);
          this.session.decisionJson(seat);
          this.session.submitJson(seat, choiceJson);
          this.ensureSchema();
          this.ctx.storage.sql.exec(
            "INSERT INTO steps (rev, seat, choice_json) VALUES (?, ?, ?)",
            Number(this.session.revision()),
            seat,
            choiceJson
          );
          this.broadcastSync(prevRev);
          return text({ ok: true, revision: Number(this.session.revision()) });
        }
        if (name === "recent_events") {
          const since = Number(args.since_revision ?? 0);
          const events = JSON.parse(this.session.eventsSinceJson(seat, BigInt(since)));
          return text({ revision: Number(this.session.revision()), events });
        }
        return err(-32601, `Unknown tool: ${name}`);
      } catch (e) {
        return err(-32000, String(e));
      }
    }

    return err(-32601, `Unknown method: ${rpc.method}`);
  }

  private async ensureLoaded(): Promise<void> {
    if (this.session && this.seatTokens) return;
    const [config, tokens] = await Promise.all([
      this.ctx.storage.get<string>("config"),
      this.ctx.storage.get<[string, string]>("tokens"),
    ]);
    if (!config || !tokens) return;

    this.ensureSchema();
    const rows = this.ctx.storage.sql
      .exec<{ seat: number; choice_json: string }>(
        "SELECT seat, choice_json FROM steps ORDER BY rev ASC"
      )
      .toArray();

    const restored = new WasmSession(JSON.parse(config) as JsGameConfig);
    for (const row of rows) {
      restored.decisionJson(row.seat);
      restored.submitJson(row.seat, row.choice_json);
    }
    this.session = restored;
    this.seatTokens = tokens;
  }
}
