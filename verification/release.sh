#!/bin/sh
# Verify the committed source archive with no sibling application or build tree.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export SORCERY_REVISION=$(git rev-parse HEAD)
git archive --format=tar --output="$tmp/source.tar" "$SORCERY_REVISION"
mkdir "$tmp/engine"
cd "$tmp/engine"
tar -xf ../source.tar
# Build outside the archive, which must hold only reviewed files.
export CARGO_TARGET_DIR="$tmp/target"
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0
cargo xtask check-archive

RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features
cargo test --locked --doc
cargo run --locked --example codegen -- --check
cargo test --locked --example codegen
cargo xtask compile-fail
sh codegen/tests/composition.sh
cargo build --locked --features serde
rustdoc --edition=2024 --test docs/integration.md \
    --extern sorcery_engine="$CARGO_TARGET_DIR/debug/libsorcery_engine.rlib" \
    -L dependency="$CARGO_TARGET_DIR/debug/deps"
cargo run --locked --example stale_decision
cargo run --locked --example opening
cargo test --locked --manifest-path xtask/Cargo.toml
cargo xtask evidence --run --require-engine
cargo run --locked --features serde --example telemetry > "$tmp/opening.jsonl"
cargo run --locked --features serde --example telemetry > "$tmp/repeated.jsonl"
cmp "$tmp/opening.jsonl" "$tmp/repeated.jsonl"
cargo xtask check-telemetry "$tmp/opening.jsonl"
