#!/bin/sh
# Build the package, then check everything that uses it: the snippets in
# docs/wasm.md, the game example and the Cloudflare example. Also check the card
# explorer, which reads the generator instead of the package, and compare the
# values that real matches return with types.d.ts.
# Needs wasm-pack, Bun and Node.js 22.19 or later. Replaces bindings/wasm/pkg.
set -eu
cd "$(dirname "$0")/../.."

cargo run --locked --example typescript --features typescript -- --check
wasm-pack build bindings/wasm --target web --release --no-opt -- --locked
(cd examples/game && bun install --frozen-lockfile)
(cd examples/cloudflare-do && bun install --frozen-lockfile)

# Both files import their neighbours, so write them beside the package.
snippets=bindings/wasm/docs-check.ts
samples=bindings/wasm/samples-check.ts
trap 'rm -f "$snippets" "$samples"' EXIT
bun bindings/wasm/samples.ts > "$samples"
awk '/^```ts$/ { on = 1; next } /^```$/ { on = 0 } on' docs/wasm.md > "$snippets"
test -s "$snippets"
examples/game/node_modules/.bin/tsc --noEmit --strict --skipLibCheck \
  --target ES2022 --module ESNext --moduleResolution bundler "$snippets" "$samples"

(cd examples/game && bun run typecheck)
bun test examples/game
(cd examples/cloudflare-do && bun run typecheck && node smoke.mjs)
(cd examples/card-explorer && bun install --frozen-lockfile && bun run typecheck && bun run build && bun test)
