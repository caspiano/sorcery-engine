# Rules verification

Run these commands from the repository root. Use Rust, Python 3 and Elan.
Elan selects the Lean version pinned in [lean-toolchain](lean-toolchain).
The [Rust comparison suite](../tests/lean/main.rs) builds the Lean library
automatically.

## Pick a check

| Goal | Command |
| --- | --- |
| Check the catalogue, source hashes and [Codex evidence](../spec/codex.md) without running scenarios | `python3 verification/evidence.py --require-engine` |
| Run only the Codex-linked scenarios | `python3 verification/evidence.py --run-codex --require-engine` |
| Run the full replay-enabled Rust suite and reconcile registered scenarios | `python3 verification/evidence.py --run --require-engine` |
| Run only the Lean comparisons, including death waves and shuffles | `cargo test --locked --features ecs-replay --test lean` |
| Check one model against Rust | `cargo test --locked --test lean damage_boards` |
| Build the Lean proofs alone | `(cd verification && lake build)` |
| Reproduce a property run | `PROPTEST_RNG_SEED=20261230 cargo test --locked --test properties` |
| Test the Python validators | `python3 -B -m unittest discover -s verification` |
| Check that the compiler rejects invalid declarations | `python3 -B codegen/tests/compile_fail.py` |
| Verify the committed source archive before a [release](../RELEASE.md) | `./verification/release.sh` |

## Read the results

- The [model reference](models.md) describes the proofs, test inputs and
  comparisons. A proof applies under its model's assumptions. Rust comparisons
  check the boards and replies that the harness exercises.
- [Game properties](models.md#game-properties) check generated positions,
  known regressions and layer dependencies. See [verification limits](limits.md)
  for card combinations and random choices that can escape a passing run.
- [Card evidence](models.md#card-evidence) explains how to review a changed
  handler, update its digest and connect a rule to a regression.

## Directory guide

[Lean models](Sorcery/) define the rules under study. [Trace programs](traces/)
generate cases and expected results. [Fixtures](fixtures/) hold shared test
rows and layer review decisions. [Evidence validators](evidence/) check the
[specification](../spec/README.md) against the compiled engine and test results.
