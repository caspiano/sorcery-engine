# Semantic effect analysis

Run these read-only queries from the engine checkout. They use the canonical catalogue and require no application checkout.

```sh
cargo run --locked --example codegen -- --impact 'Dodge Roll'
cargo run --locked --example codegen -- --impact 'Permafrost#Static/0'
cargo run --locked --example codegen -- --analysis > /tmp/effects-before.json
# After editing declarations or their projections
cargo run --locked --example codegen -- --analysis-diff /tmp/effects-before.json
```

## Reading the result

A key identifies one occurrence by printing, hook and ordinal. An occurrence describes a clause. Several clauses may share one execution. Never use the number of occurrences to infer how many times an effect executes.

Dodge Roll's second occurrence writes Location and emits Move. Permafrost's continuous effect applies Here, listens for Move and can clear Disabled. In the Dodge Roll result, look for `Permafrost#Static/0` in both `may_invalidate.Location` and `may_trigger.Move`. In the Permafrost result, look for `Dodge Roll#AttackResponse/1` under the two reverse relationships.

A candidate tells you what to test. For example, move a disabled minion off Permafrost and check that the held effect expires. Also check a minion that stays on the site. The query cannot establish that the board permits the move or that a Rust handler actually clears the state.

## Delayed effects

Dream-Quest writes Disabled with `application: "Begin"` on Cast/0. StartOfTurn/1 requires the same application from Cast/0. The compiler requires exactly one matching origin within the printing with the same subject role and resource. The supported protocol requires a cast listener, a delayed set, and successful scheduling for the next turn. A start listener must precede the application check, with optional clearing afterward. Unsupported branch or scope combinations fail compilation. The report indexes both Disabled and Existence as dependencies of the wake offer. A later Sleep invalidates the old choice even when the selected unit is asleep again.

The runtime stores an application counter on the unit. Every successful sleep gets a new ID. The queued effect and open choice both carry the expected ID. A blocked sleep creates no offer. These IDs are private game state and are not client choice IDs.

## What the compiler computes

1. The [occurrence selectors](../spec/occurrences.tsv) join the [reviewed routes](../spec/clauses.tsv) by card, hook and ordinal. The compiler checks unique ownership, resolves each printed fragment and checks native handler references against the named source file.
2. The [projector](abstract_rules.rs) interprets bound operands and emitted program evidence. Resumable sequences use the same lowered operations as execution, sliced at the boundary between printed clauses. Each ability retains ordered terms, roles, quantities, branches, scopes, durations and conditions. `Native` identifies a Rust consumer. Its effect description comes from the typed rule. The historical `is_tier2` flag has no role in analysis.
3. The [summary](analysis.rs) records resource reads and writes, emitted events, listeners, choices, hidden information, reveal, randomness, forced steps and copied magic. Spending reads the previous balance. Addition and multiplication read the previous value except for continuous and source-present contributions, which register a modifier. A transfer reads its source and modifies both zones. A forced step bypasses voluntary movement allowance.
4. Continuous and source-present terms bring the occurrence's reads into its dependency set. A local ongoing scope adds Location. Source presence adds Existence. The [impact query](analysis/query.rs) joins writers to these dependencies and emitters to listeners in both directions.

A clause key identifies the printed part of a rule. The program groups
the parts of one execution. For example, the first clause of Riptide
declares a forced step. Its second clause declares the private draw from
either deck. The two sets of ordinary casting requirements describe one
cast. Keep the clause keys when filtering for effects visible to a viewer.

These are conservative candidates within the modeled terms. The joins ignore object identity, simultaneous legality and branch compatibility. Conditions expressed only as prose do not create dependencies. Dynamic copied magic is flagged without expanding every possible copied spell. A source reference check verifies the handler text exists. It cannot prove that the implementation agrees with the projection.

## Testing movement contracts

The [generated interaction cases](analysis/interactions.rs) enumerate every combat response with the adjacent evasion operation against every departure policy. They check that the corresponding movement event and listener appear in the report, then play the attack, cast and move through the public engine API. A stationary unit acts as a control. Tests in [relocation](../src/ecs/relocate.rs) cover transported units, displacement and speculative teleports.

```sh
cargo test --locked --example codegen analysis::
cargo test --locked --features ecs-replay --test catalog_zone_choices dream_quest
```

A submerge on water entry is another movement event. Mariner's Curse emits Move when it successfully changes depth. Unland Eel listens for that movement and can offer its controller a drag. An accepted drag that changes depth emits Move again. The compiler tests compare the selected unit’s location and the forced movement trace with the declared writes and events. The generated combat cases also check Ward and Disabled transitions. These checks cover the observed fields and scenarios only. The discovery combat tests cover accepting the drag and declining it without losing the suspended attack.

## Reviewing a change

The versioned JSON snapshot contains an occurrence map and four inverse indexes. A diff returns added and removed keys and both versions of changed records. It compares terms including numeric operands, summaries, binding, checkpoint, route and printed metadata carried by the ability. Source moves and renamed tests alone are ignored. Handler implementation changes that leave projections unchanged need runtime tests.

Run `cargo run --locked --example codegen -- --check` before committing. Active routes need a binding, known terms and more than a listener or standard payment. Inert clauses and characteristic-only cards have no terms. The full application check also compares printed fragments, checkpoints, routes and handlers with the application ledger.

When changing the catalogue, review the selector for each affected occurrence. `TEXT` selects the full instruction and `LINE_1` the first line. A range such as `0..12` selects UTF-8 bytes with an exclusive end. A leading `=` preserves the ledger spelling when a reviewed fragment differs from the printing. Recheck ranges after any text edit.

## Workload

The compiler builds the report once per query or full check. The snapshot records each clause and its index memberships. Count entries in the generated snapshot for the build under review. Sorted maps give stable output and avoid materialising a full pair matrix. No analysis data enters game state or replay records. For a catalogue change, compare the snapshot and run the compiler tests. For a representation-only change, require an empty semantic diff and unchanged generated runtime tables.
