#!/bin/sh
# Exercise the actual generated tables in an isolated engine with the existing turn helpers.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
engine="$work/sorcery-engine"
mkdir -p "$engine/tests"
cp -R src benches examples codegen Cargo.* "$engine/"
cp cards/catalogue.json "$work/input.json"
cargo xtask compose-cards "$work/input.json"
# Both synthetic inputs must stay outside the production evidence join.
cargo run --locked --offline --example codegen -- --effects --input "$work/input.json" --out "$engine"
cargo run --locked --offline --example codegen -- --cards --input "$work/layers.json" --out "$engine"
cat tests/catalog_minion_turn_choices.rs \
    codegen/tests/fixtures/composition.rs > "$engine/tests/composition.rs"
cat tests/catalog_zone_choices.rs \
    codegen/tests/fixtures/delayed.rs > "$engine/tests/delayed.rs"
CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --offline --manifest-path "$engine/Cargo.toml" --test composition --test delayed -- composed_card
