# Cloudflare Durable Objects match server

A production-ready match server example using `sorcery-engine-wasm` inside a
Cloudflare Durable Object with WebSocket Hibernation.

## Features

- **Single authoritative writer per match:** One `MatchRoom` Durable Object
  owns one `WasmSession`.
- **Zero idle compute cost:** Uses the WebSocket Hibernation API
  (`ctx.acceptWebSocket`), so idle connections accrue 0 GB-s.
- **Per-seat authentication:** `POST /matches` returns two seat tokens.
  Spectators connect without a token and receive only public events.
- **Deterministic crash and hibernation recovery:** Persists `GameConfig` and
  accepted steps in Durable Object storage and replays them on wake.
- **Card-centric queries:** Supports `{ "type": "choices_from", "source": ... }`
  for click-on-card tabletop clients.

## Run locally

1. Build the WASM package. Workers load the `web` target: Wrangler supplies the
   compiled module and `match_room.ts` passes it to `initSync`.

```sh
cd bindings/wasm
wasm-pack build --target web --release
```

2. Install dependencies and start Wrangler, which needs Node.js 22.19 or later:

```sh
cd ../../examples/cloudflare-do
npm install
npm run dev
```

3. Create a match. `config.mjs` prints a sample config with the card IDs of
   this build:

```sh
node config.mjs > match-config.json
curl -X POST http://127.0.0.1:8787/matches \
  -H "content-type: application/json" \
  -d @match-config.json
```

4. Connect Seat 0, Seat 1, or a Spectator over WebSocket:

- Seat 0: `ws://127.0.0.1:8787/matches/<matchId>/ws?token=<seatTokens[0]>`
- Seat 1: `ws://127.0.0.1:8787/matches/<matchId>/ws?token=<seatTokens[1]>`
- Spectator: `ws://127.0.0.1:8787/matches/<matchId>/ws`

`npm run smoke` plays the opening on a local Worker, restarts it and checks
that the match recovers.
