#!/bin/sh
# Build the package, then check everything that uses it: the snippets in
# docs/wasm.md, the game example and the Cloudflare example.
# Needs wasm-pack, Bun and Node.js 22.19 or later. Replaces bindings/wasm/pkg.
set -eu
cd "$(dirname "$0")/../.."

wasm-pack build bindings/wasm --target web --release --no-opt -- --locked
(cd examples/game && bun install --frozen-lockfile)
(cd examples/cloudflare-do && bun install --frozen-lockfile)

# The snippets import from ./pkg and ./types, so check them beside both.
snippets=bindings/wasm/docs-check.ts
trap 'rm -f "$snippets"' EXIT
awk '/^```ts$/ { on = 1; next } /^```$/ { on = 0 } on' docs/wasm.md > "$snippets"
test -s "$snippets"
examples/game/node_modules/.bin/tsc --noEmit --strict --skipLibCheck \
  --target ES2022 --module ESNext --moduleResolution bundler "$snippets"

(cd examples/game && bun run typecheck)
bun test examples/game
(cd examples/cloudflare-do && bun run typecheck && node smoke.mjs)
