import { MatchRoom } from "./match_room";

export { MatchRoom };

export interface Env {
  MATCH_ROOM: DurableObjectNamespace<MatchRoom>;
}

/**
 * HTTP & WebSocket entrypoint for the Sorcery match server.
 *
 * Routes:
 * - POST /matches              Create a new match room and return seat tokens.
 * - GET  /matches/:id/ws       Upgrade a player or spectator WebSocket.
 * - GET  /matches/:id/status   Inspect revision and pending seats.
 */
export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    // Create a match: POST /matches with a GameConfig JSON body.
    if (request.method === "POST" && url.pathname === "/matches") {
      const matchId = crypto.randomUUID();
      const id = env.MATCH_ROOM.idFromName(matchId);
      const stub = env.MATCH_ROOM.get(id);
      const initReq = new Request("https://match.internal/start", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: request.body,
      });
      const res = await stub.fetch(initReq);
      if (!res.ok) return res;
      const data = await res.json<Record<string, unknown>>();
      return Response.json({ matchId, ...data }, { status: 201 });
    }

    // Match-scoped routes: /matches/:id/(ws|status|mcp)
    const matchRoute = /^\/matches\/([a-zA-Z0-9-]+)\/(ws|status|mcp)$/.exec(url.pathname);
    if (matchRoute) {
      const [, matchId, action] = matchRoute;
      const id = env.MATCH_ROOM.idFromName(matchId);
      const stub = env.MATCH_ROOM.get(id);
      const forwardedUrl = new URL(`https://match.internal/${action}${url.search}`);
      return stub.fetch(new Request(forwardedUrl, request));
    }

    return Response.json({ error: "not_found" }, { status: 404 });
  },
};
