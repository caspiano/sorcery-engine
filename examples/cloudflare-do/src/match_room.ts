import { DurableObject } from "cloudflare:workers";
import {
  initSync,
  Match,
  type ChoiceSource,
  type EngineError,
  type MatchConfig,
  type Player,
  type Reply,
} from "sorcery-engine-wasm";
import wasm from "sorcery-engine-wasm/sorcery_engine_wasm_bg.wasm";

initSync({ module: wasm });

type SeatRole = Player | "spectator";

type ClientMessage =
  | ({ type: "submit" } & Reply)
  | { type: "choices_from"; source: ChoiceSource }
  | { type: "ping" };

/**
 * Authoritative single-writer match room backed by `sorcery-engine-wasm`.
 *
 * Uses Cloudflare's WebSocket Hibernation API so idle matches accrue 0 GB-s
 * compute duration while keeping player and spectator connections open.
 */
export class MatchRoom extends DurableObject {
  private session: Match | null = null;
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
        revision: this.session.revision,
        pending: this.session.pendingPlayers(),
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
    let session: Match;
    try {
      session = new Match(JSON.parse(configJson) as MatchConfig);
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
      revision: session.revision,
      pending: session.pendingPlayers(),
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
          : "spectator";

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
        const choices = this.session.choicesFrom(role, msg.source);
        ws.send(JSON.stringify({ type: "choices", source: msg.source, choices }));
      } catch (err) {
        this.sendError(ws, (err as EngineError).code);
      }
      return;
    }

    if (msg.type === "submit") {
      if (role !== 0 && role !== 1) {
        this.sendError(ws, "forbidden", "Spectators cannot submit replies");
        return;
      }
      try {
        this.submit(this.session, role, { revision: msg.revision, choice: msg.choice });
      } catch (err) {
        const { code } = err as EngineError;
        this.sendError(ws, code);
        if (code === "stale") this.sendSync(ws, role, this.session.revision);
      }
    }
  }

  /** Apply one reply, store it for recovery and tell everyone. Throws `EngineError`. */
  private submit(session: Match, seat: Player, reply: Reply): void {
    const { revision, choice } = session.submit(seat, reply);
    this.ensureSchema();
    this.ctx.storage.sql.exec(
      "INSERT INTO steps (rev, seat, choice_json) VALUES (?, ?, ?)",
      revision,
      seat,
      JSON.stringify(choice)
    );
    this.broadcastSync(reply.revision);
  }

  async webSocketClose(ws: WebSocket): Promise<void> {
    ws.close(1000, "closed");
  }

  private socketRole(ws: WebSocket): SeatRole {
    const tag = this.ctx.getTags(ws)[0] ?? "seat:spectator";
    const parsed = Number(tag.split(":")[1]);
    return parsed === 0 || parsed === 1 ? parsed : "spectator";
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
      if (role === "spectator") {
        cachedSpectatorPayload ??= this.buildSyncPayload("spectator", sinceRev);
        if (cachedSpectatorPayload) ws.send(cachedSpectatorPayload);
      } else {
        this.sendSync(ws, role, sinceRev);
      }
    }
  }

  private buildSyncPayload(role: SeatRole, sinceRev: number): string | null {
    if (!this.session) return null;
    const revision = this.session.revision;
    const pending: number[] = this.session.pendingPlayers();
    const view = this.session.observe(role);
    const events = this.session.eventsSince(role, sinceRev);
    const decision =
      role === "spectator" ? undefined : this.session.decision(role);

    return JSON.stringify({
      type: "sync",
      revision,
      role,
      pending,
      view,
      decision: decision ?? null,
      events,
    });
  }

  private sendSync(ws: WebSocket, role: SeatRole, sinceRev: number): void {
    const payload = this.buildSyncPayload(role, sinceRev);
    if (payload) ws.send(payload);
  }

  private sendError(ws: WebSocket, code: string, message?: string): void {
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
            description: "Submit a legal Choice from list_choices, with the revision it came with.",
            inputSchema: {
              type: "object",
              properties: { revision: { type: "number" }, choice: { type: "object" } },
              required: ["revision", "choice"],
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
            revision: this.session.revision,
            pending: this.session.pendingPlayers(),
            view: this.session.observe(seat),
          });
        }
        if (name === "list_choices") {
          const dec = this.session.decision(seat);
          if (!dec) return text({ pending: false, choices: [] });
          if (args.source) {
            const choices = this.session.choicesFrom(seat, args.source as ChoiceSource);
            return text({ pending: true, revision: dec.revision, choices });
          }
          return text({
            pending: true,
            revision: dec.revision,
            visible_choices: dec.view.visible_choices,
            special_choices: dec.special,
          });
        }
        if (name === "submit_choice") {
          this.submit(this.session, seat, args as Reply);
          return text({ ok: true, revision: this.session.revision });
        }
        if (name === "recent_events") {
          const since = Number(args.since_revision ?? 0);
          const events = this.session.eventsSince(seat, since);
          return text({ revision: this.session.revision, events });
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
      .exec<{ rev: number; seat: Player; choice_json: string }>(
        "SELECT rev, seat, choice_json FROM steps ORDER BY rev ASC"
      )
      .toArray();

    const restored = new Match(JSON.parse(config) as MatchConfig);
    for (const row of rows) {
      restored.submit(row.seat, { revision: row.rev - 1, choice: JSON.parse(row.choice_json) });
    }
    this.session = restored;
    this.seatTokens = tokens;
  }
}
