# Compiling cards

The engine owns its [catalogue](../cards/catalogue.json), [card DSL](dsl/README.md) and [generated tables](../src/generated/). Cargo builds the compiler as an example in this package. Applications consume the checked-in tables and do not run code generation during a build.

The ordered JSON contains printing data. Properties and hooks live in the DSL. After changing the catalogue, run `cargo run --locked --example codegen -- --refresh-printings` and review the changes to [printed.rs](../cards/printed.rs) and all corresponding `///` headers. This generated snapshot supplies symbols and reviewed text selectors. Normal generation checks its freshness. Never edit it by hand.

## Inspect effects

Start with `cargo run --locked --example codegen -- --explain DreamQuest` to see one declaration, implicit instructions and their consumers. Use `--inventory` to list every declaration and `--audit-custom` to inspect the registered exceptions. Run `cargo run --locked --example codegen -- --impact "Dodge Roll"` to find potential triggers and effects that may need reevaluation. See [semantic effect analysis](analysis.md) for per-clause queries, snapshots, diffs and limitations.

## Change a card

1. Find the printing by type and Rust symbol in [dsl/cards](dsl/cards/). A single definition can cover several printings. Preserve catalogue order because the engine uses row indices as card IDs.
2. For new printings add a checked declaration and tests. For new instructions record the selector and checkpoint in [occurrences.tsv](../spec/occurrences.tsv), and review the handler and scenarios in [clauses.tsv](../spec/clauses.tsv) using the [evidence workflow](../verification/README.md). The compiler collects each supported instruction from its declaration.
3. Change the declaration, then run `cargo run --locked --example codegen` from the engine root. Review the diff in `src/generated/`.
4. Test the affected game interactions and run the checks below. Include a variant that changes an operand or combines abilities when adding a rule.

```sh
cargo run --locked --example codegen -- --check
cargo test --locked --example codegen
cargo xtask compile-fail
sh codegen/tests/composition.sh
```

The first command fails on stale output without writing files. The [negative fixtures](../xtask/src/compile_fail.rs) require expected diagnostics for invalid instructions. The composition suite compiles synthetic cards into a temporary engine and runs gameplay tests offline. Fetch dependencies first with `cargo fetch --locked` on a fresh machine. Cargo fetches and builds the small [xtask](../xtask/) crate the first time you run it.

To inspect a different catalogue, pass `--input FILE --out DIRECTORY` after Cargo's `--`. The output goes under `DIRECTORY/src/generated/`. Use `--effects` for the effects table alone or `--cards` for the other tables.

## Optional application export

With the companion application checked out alongside the engine as `../sorcery`, run the following to regenerate engine tables, discovery profiles and their shared wire types, token data and clause reports together.

```sh
cargo run --locked --example codegen -- --app ../sorcery
cargo run --locked --example codegen -- --app ../sorcery --check
```

The first command also updates the catalogue digest, handlers, source files and source digests in the application ledger to match [clauses.tsv](../spec/clauses.tsv). It stops if the text, checkpoint or route of a clause differs, because those need a review. The second command also checks catalogue reordering, renamed instructions, repeated handlers and operation coverage against the ledger. The ledger supplies review evidence only. It is never loaded for engine-only generation.
