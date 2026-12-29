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

For a browser build without a bundler, pass `--target web`. For Node.js, pass
`--target nodejs`.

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
