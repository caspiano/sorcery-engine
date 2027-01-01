# WebAssembly and TypeScript bindings

[Overview](../README.md) · [Integrator guide](integration.md) · [Action reference](actions.md)

The core `sorcery-engine` crate compiles to `wasm32-unknown-unknown` with no
OS or network dependencies. The [WASM wrapper crate](../bindings/wasm/)
exposes card lookup, deck validation and `Match`, a hosted match. Values cross
as plain objects, and the package declares a TypeScript type for each of them.
The [type file](../bindings/wasm/types.d.ts) is generated from the Rust types.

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
import { Match, type EngineError, type MatchConfig, type Player } from "./pkg/sorcery_engine_wasm";

function start(config: MatchConfig) {
  const match = new Match(config);
  const [seat] = match.pendingPlayers();
  const decision = match.decision(seat);
  if (decision?.view.visible_choices.length) {
    const { revision } = decision;
    const receipt = match.submit(seat, { revision, choice: { Visible: 0 } });
    console.log(receipt.revision, receipt.events);
  }
  return match;
}
```

A reply names the revision of the decision that it answers. Send `revision` to
the player with the decision, and take it back with their choice. `submit`
then refuses a late or repeated reply. `decision` has no side effects, so you
can ask for it as often as you like.

## Handle a refusal

Everything that the package refuses throws an `Error` with a stable `code`:

| Code | Meaning |
| --- | --- |
| `invalid_input` | An argument has the wrong shape |
| `illegal_deck` | A deck breaks its format's rules: read `seat` and `violations` |
| `invalid_deck` | A deck or its public reference is malformed: read `seat` |
| `no_decision` | The seat has nothing to decide now |
| `stale` | The reply answers an earlier revision |
| `invalid_choice` | The decision does not offer this choice |
| `rejected` | The engine refused the choice: keep the message on the host |
| `invalid_replay` | The recovery log is damaged or belongs to another build |

```ts
function answer(match: Match, seat: Player, revision: number, index: number) {
  try {
    match.submit(seat, { revision, choice: { Visible: index } });
  } catch (error) {
    if ((error as EngineError).code !== "stale") throw error;
  }
  return match.decision(seat);
}
```

## Build a deck from names

`resolveCard` returns what a deck pile takes: a numeric ID, or
`[id, serial, mark]` for a card with a pre-game mark.

```ts
import { resolveCard, type Deck } from "./pkg/sorcery_engine_wasm";

function pile(names: string[]) {
  return names.map((name) => {
    const card = resolveCard(name);
    if (card === undefined) throw new Error(`unknown card: ${name}`);
    return card;
  });
}

const [avatar] = pile(["Magician"]);
const deck: Deck = {
  avatar,
  spellbook: pile(["Treasure Map [X=B2]", ...Array(59).fill("Grey Wolves")]),
  atlas: [],
  collection: [],
};
```

`cardByName` returns the ID alone and drops the mark, so a deck with a
Treasure Map needs `resolveCard`. The match refuses a mark that the card
does not take, and any serial other than 0.

## Preview a choice and record its effects

Use `forkForStudy()` on the host to preview one reply at the current revision.
The fork retains commitments and the revision. Its event history starts empty. Release it when the preview is complete.

```ts
function preview(match: Match, seat: Player, index: number) {
  const fork = match.forkForStudy();
  try {
    return fork.submit(seat, { revision: fork.revision, choice: { Visible: index } }).events;
  } finally {
    fork.free();
  }
}
```

On the live match, `submit` commits the reply. The receipt pairs the resulting revision with
the chooser, acting seat, selected choice, resolved action and public events
in engine order. A commitment can have a null action and no events. Keep the
receipt private. A preview can reveal future outcomes even when its events
use spectator redaction.

The [game example](../examples/game/playback.ts) keeps periodic forks
and replays the intervening replies to inspect earlier decisions.

## Record, restore and concede

Create the match with `Match.recording` to keep a recovery log. Store
`replayJson()` privately, because it holds both decks and the seed. Pass it to
`restoreJson` with the same build name to rebuild the match and continue
recording. `replayJson()` is `undefined` on a match made with the constructor.

```ts
function concedeAndRecover(config: MatchConfig, build: string) {
  const match = Match.recording(config, build);
  match.concede(0);
  const log = match.replayJson()!;
  match.free();
  return Match.restoreJson(log, build);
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
function moveVia(match: Match, seat: Player, unit: number, squares: number[]) {
  const { revision } = match;
  let path: string | undefined;
  for (const square of squares) {
    const steps = match.routeExtensions(seat, unit, path);
    const next = steps.find(({ destination }) => destination.sq === square);
    if (!next) throw new Error("Not a legal step");
    path = next.path;
  }
  const choice = match.routeChoice(seat, unit, path);
  if (!choice) throw new Error("Not a legal route");
  match.submit(seat, { revision, choice });
}
```

When a carrier has too many possible loads to list, the decision has a `cargo`
array instead. Pick live IDs from one entry:

```ts
function pickUpMost(match: Match, seat: Player) {
  const decision = match.decision(seat);
  const cargo = decision?.cargo ?? [];
  const group = cargo.findIndex((menu) => menu.pickup);
  if (!decision || group < 0) return;
  const { artifacts, passengers, passenger_limit } = cargo[group];
  // One reply names up to 16 cards. After 16, the next decision offers the rest.
  const items = artifacts.slice(0, 16);
  const riders = passengers.slice(0, Math.min(passenger_limit, 16 - items.length));
  const choice = match.cargoChoice(seat, group, items, riders);
  if (choice) match.submit(seat, { revision: decision.revision, choice });
}
```

Both helpers return the `Choice` to submit, or `undefined` if the current
decision does not offer it.

## Change a type

After you change a serialized Rust type, regenerate the TypeScript file:

```sh
cargo run --example typescript --features typescript
```

A type that a decision or receipt can hold must derive `ts_rs::TS` behind the
`typescript` feature, so the build fails if you forget a new one.
