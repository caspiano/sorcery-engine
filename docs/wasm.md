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
import { WasmSession, validateDeckJson } from "./pkg/sorcery_engine_wasm";
import type { Event } from "./types";

const errors: string[] = JSON.parse(
  validateDeckJson("Constructed", JSON.stringify([
    { zone: "Avatar", name: "Magician", quantity: 1 },
    { zone: "Spellbook", name: "Grey Wolves", quantity: 60 },
  ]))
);

const session = new WasmSession(configJson);
const decisionJson = session.decisionJson(0);
session.submitJson(0, JSON.stringify({ Visible: 0 }));
const events: Event[] = JSON.parse(session.eventsSinceJson(255, 0));
```
