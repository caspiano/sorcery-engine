#!/bin/sh
set -eu
cd "$(dirname "$0")"
python3 -B test_evidence.py
cargo run --quiet --locked --example delayed_reply
lake build
lake env lean -DwarningAsError=true Audit.lean
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
python3 - <<'PY' > "$tmp/cases"
from itertools import product

for ids in ("", "0", "01", "012", "010"):
    for size in range(5):
        for ops in product("012fn", repeat=size):
            print(ids + "/" + "".join(ops))
print("012/21fnnnn")
print("0123456789" * 4 + "/" + "9876543210" * 4 + "f" + "n" * 41)
PY
lake env lean -DwarningAsError=true --run Trace.lean < "$tmp/cases" > "$tmp/lean"
cargo run --locked --quiet --example trigger_order_trace < "$tmp/cases" > "$tmp/rust"
diff -u "$tmp/lean" "$tmp/rust"
echo "Matched $(wc -l < "$tmp/cases" | tr -d ' ') trigger traces."

python3 - <<'PY' > "$tmp/death-cases"
from itertools import product

choices = [f"{player}{id}" for player in range(2) for id in (0, 1, 2, 3, 9)]
for active, zero, one in product(range(2), range(3), range(3)):
    for size in range(3):
        for ops in product(choices, repeat=size):
            print(f"{active}{zero}{one}/" + "".join(ops))

for active, child in product(range(2), (2, 3)):
    print(f"n{active}/{1-active}{child}{active}9{active}{child}{active}{child}")

for order in product((0, 1), (2, 3), (4, 5)):
    print("w/" + "".join(f"19{0}{id}" for id in order) + "05")
PY
lake env lean -DwarningAsError=true --run DeathTrace.lean < "$tmp/death-cases" > "$tmp/death-lean"
cargo run --locked --quiet --features ecs-replay --example death_trace < "$tmp/death-cases" > "$tmp/death-rust"
diff -u "$tmp/death-lean" "$tmp/death-rust"
echo "Matched $(wc -l < "$tmp/death-cases" | tr -d ' ') DeathFlow traces between Frames and Lean."

python3 - <<'PY' > "$tmp/collection-cases"
from itertools import product

for size in range(4):
    for cards in product("avtwx", repeat=size):
        draws = "".join(cards)
        print(f"{draws}/")
        for play in "vt":
            if play in draws:
                print(f"{draws}/{play}")
print("vwwatxxvta/t")
PY
lake env lean -DwarningAsError=true --run CollectionTrace.lean < "$tmp/collection-cases" > "$tmp/collection-lean"
cargo run --locked --quiet --example collection_observation_trace < "$tmp/collection-cases" > "$tmp/collection-rust"
diff -u "$tmp/collection-lean" "$tmp/collection-rust"
echo "Matched $(wc -l < "$tmp/collection-cases" | tr -d ' ') Collection observation traces between Frames and Lean."

lake env lean -DwarningAsError=true --run PowerControlTrace.lean > "$tmp/power-control"
diff -u power-control.txt "$tmp/power-control"
lake env lean -DwarningAsError=true --run PowerRemovalTrace.lean > "$tmp/power-removal"
diff -u power-removal.txt "$tmp/power-removal"
cargo test --locked --test ongoing_layers

lake env lean -DwarningAsError=true --run ReachabilityTrace.lean > "$tmp/reachability"
cargo run --locked --quiet --example reachability_trace < "$tmp/reachability"

lake env lean -DwarningAsError=true --run DeclaredDrawTrace.lean > "$tmp/declared-draw"
diff -u declared-draw.txt "$tmp/declared-draw"
cargo test --locked --features ecs-replay --test vaults

lake env lean -DwarningAsError=true --run StartTrace.lean > "$tmp/start"
diff -u start.txt "$tmp/start"
lake env lean -DwarningAsError=true --run RevealTrace.lean > "$tmp/reveal"
diff -u reveal.txt "$tmp/reveal"
cargo test --locked --features ecs-replay --test transition_invariants --test chaoswish

lake env lean -DwarningAsError=true --run ArrivalTrace.lean > "$tmp/arrivals"
diff -u arrivals.txt "$tmp/arrivals"
lake env lean -DwarningAsError=true --run PriorityTrace.lean > "$tmp/priority"
diff -u priority.txt "$tmp/priority"
cargo test --locked --features ecs-replay --lib

python3 - <<'PY' > "$tmp/mulligans"
from itertools import permutations, product

for n in (6, 7):
    for a, b in product(range(4 if n == 6 else 1), range(4)):
        for count in range(4):
            for picks in permutations(range(n), count):
                print(n, a, b, *picks)
PY
lake env lean -DwarningAsError=true --run MulliganTrace.lean < "$tmp/mulligans" > "$tmp/mulligan-lean"
cargo run --locked --quiet --example mulligan_trace < "$tmp/mulligans" > "$tmp/mulligan-rust"
diff -u "$tmp/mulligan-lean" "$tmp/mulligan-rust"
echo "Matched $(wc -l < "$tmp/mulligans" | tr -d ' ') opening hand and pile orders."

lake env lean -DwarningAsError=true --run ShuffleTrace.lean > "$tmp/shuffle-lean"
cargo run --locked --quiet --features ecs-replay --example shuffle_trace > "$tmp/shuffle-rust"
diff -u "$tmp/shuffle-lean" "$tmp/shuffle-rust"
echo "Matched $(wc -l < "$tmp/shuffle-lean" | tr -d ' ') shuffled piles and outgoing seeds."
