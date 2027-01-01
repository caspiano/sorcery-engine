# WebAssembly and TypeScript bindings

[Overview](../README.md) · [Integrator guide](integration.md) · [Action reference](actions.md)

The core `sorcery-engine` crate compiles to `wasm32-unknown-unknown` with no
OS or network dependencies. The [WASM wrapper crate](../bindings/wasm/)
exposes deck validation, card lookup, `WasmSession` and TypeScript definitions
([types.d.ts](../bindings/wasm/types.d.ts)).

## Build the WASM package

1. Install the WebAssembly target:

```sh
rustup target add wasm32-unknown-unknown
```

2. Install `wasm-pack`, then build the ESM package from `bindings/wasm`:

```sh
cd bindings/wasm
wasm-pack build --target bundler --release
```

For a browser build without a bundler, or for Cloudflare Workers, pass
`--target web` and initialize the module before you use it. The
[Cloudflare example](../examples/cloudflare-do/src/match_room.ts) shows how.
For Node.js, pass `--target nodejs`.

After you change the bindings, run `bindings/wasm/check.sh`. It builds the
package, typechecks the snippets on this page and runs both examples.

## Tree-shaking and binary size

JavaScript bundlers cannot tree-shake functions inside a `.wasm` binary.
`bindings/wasm/Cargo.toml` reduces binary size at compile time with
`opt-level = "z"`, `lto = true`, `panic = "abort"` and `strip = true`.

If your app only validates decks, build without the match session:

```sh
wasm-pack build --target bundler --release -- --no-default-features --features deck
```

## Example in TypeScript

```ts
import { WasmSession, type JsGameConfig } from "./pkg/sorcery_engine_wasm";
import type { Event, Receipt } from "./types";

function start(config: JsGameConfig) {
  const session = new WasmSession(config);
  const seat = session.pendingPlayers()[0];
  const decision = session.decisionJson(seat);
  if (decision && JSON.parse(decision).view.visible_choices.length) {
    const reply = JSON.stringify({ Visible: 0 });
    const receipt: Receipt = JSON.parse(session.submitWithReceiptJson(seat, reply));
    console.log(receipt.revision, receipt.events);
  }
  return session;
}
```

## Build a deck from names

`resolveCard` returns what a deck pile takes: a numeric ID, or
`[id, serial, mark]` for a card with a pre-game mark.

```ts
import { resolveCard, type JsDeckSpec } from "./pkg/sorcery_engine_wasm";

function pile(names: string[]) {
  return names.map((name) => {
    const card = resolveCard(name);
    if (card === undefined) throw new Error(`unknown card: ${name}`);
    return card;
  });
}

const [avatar] = pile(["Magician"]);
const deck: JsDeckSpec = {
  avatar,
  spellbook: pile(["Treasure Map [X=B2]", ...Array(59).fill("Grey Wolves")]),
  atlas: [],
  collection: [],
};
```

`cardByName` returns the ID alone and drops the mark, so a deck with a
Treasure Map needs `resolveCard`. The session refuses a mark that the card
does not take, and any serial other than 0.

## Preview a choice and record its effects

Use `forkForStudy()` on the host to preview one reply at the current revision.
The fork retains commitments and requires its own decision. Its event history
starts empty. Release it when the preview is complete.

```ts
function preview(session: WasmSession, seat: number, index: number): Event[] {
  const fork = session.forkForStudy();
  try {
    if (!fork.decisionJson(seat)) throw new Error("No pending decision");
    const reply = JSON.stringify({ Visible: index });
    const result: Receipt = JSON.parse(fork.submitWithReceiptJson(seat, reply));
    return result.events;
  } finally {
    fork.free();
  }
}
```

On the live session, call `submitWithReceiptJson` once against the issued
decision to commit the reply. The receipt pairs the resulting revision with
the chooser, acting seat, selected choice, resolved action and public events
in engine order. A commitment can have a null action and no events. Keep the
receipt private. A preview can reveal future outcomes even when its events
use spectator redaction.

The [game example](../examples/game/playback.ts) keeps periodic forks
and replays the intervening replies to inspect earlier decisions.

## Record, restore and concede

Create the session with `WasmSession.recording` to keep a recovery log. Store
`replayJson()` privately, because it holds both decks and the seed. Pass it to
`restoreJson` with the same build name to rebuild the match and continue
recording. `replayJson()` is `undefined` on a session made with the constructor.

```ts
function concedeAndRecover(config: JsGameConfig, build: string) {
  const session = WasmSession.recording(config, build);
  session.concede(0);
  const log = session.replayJson()!;
  session.free();
  return WasmSession.restoreJson(log, build);
}
```

`concede(seat)` ends the match for the other seat and emits an `outcome`
event. Like any accepted reply it advances the revision, so earlier decisions
expire. See [recovery](integration.md#recovery-and-diagnostics) for how to
choose the build name.

## Choose a route or a large load

A decision lists representative routes, not every path. To take a different
one, build it a step at a time. Omit the path to start. `path` is opaque, so
show `destination` to the player.

```ts
import type { CargoMenu, RouteExtension } from "./types";

function moveVia(session: WasmSession, seat: number, unit: number, squares: number[]) {
  if (!session.decisionJson(seat)) throw new Error("No pending decision");
  let path: string | undefined;
  for (const square of squares) {
    const steps: RouteExtension[] = JSON.parse(session.routeExtensionsJson(seat, unit, path));
    const next = steps.find(({ destination }) => destination.sq === square);
    if (!next) throw new Error("Not a legal step");
    path = next.path;
  }
  const choice = session.routeChoiceJson(seat, unit, path);
  if (!choice) throw new Error("Not a legal route");
  session.submitJson(seat, choice);
}
```

When a carrier has too many possible loads to list, the decision has a `cargo`
array instead. Pick live IDs from one entry:

```ts
function pickUpMost(session: WasmSession, seat: number) {
  const cargo: CargoMenu[] = JSON.parse(session.decisionJson(seat) ?? "{}").cargo ?? [];
  const group = cargo.findIndex((menu) => menu.pickup);
  if (group < 0) return;
  const { artifacts, passengers, passenger_limit } = cargo[group];
  // One reply names up to 16 cards. After 16, the next decision offers the rest.
  const items = artifacts.slice(0, 16);
  const riders = passengers.slice(0, Math.min(passenger_limit, 16 - items.length));
  const choice = session.cargoChoiceJson(seat, group, items, riders);
  if (choice) session.submitJson(seat, choice);
}
```

Both helpers return the JSON `Choice` to submit, or `undefined` if the current
decision does not offer it. Pass that string on unchanged.
