# Semantic effect analysis

Run these read-only queries from the engine checkout. They use the canonical catalogue and require no application checkout.

```sh
cargo run --locked --example codegen -- --explain 'Riptide'
cargo run --locked --example codegen -- --explain 'DreamQuest#StartOfTurn/1'
cargo run --locked --example codegen -- --inventory > /tmp/card-inventory.json
cargo run --locked --example codegen -- --audit-bindings
cargo run --locked --example codegen -- --audit-custom
cargo run --locked --example codegen -- --layer-cycles
cargo run --locked --example codegen -- --layer-rules
cargo run --locked --example codegen -- --impact 'Dodge Roll'
cargo run --locked --example codegen -- --impact 'Permafrost#Static/0'
cargo run --locked --example codegen -- --analysis > /tmp/effects-before.json
# After editing declarations or their projections
cargo run --locked --example codegen -- --analysis-diff /tmp/effects-before.json
```

## Reading the result

Use the printed name or its Rust symbol for `--explain` and `--impact`. Append `#Hook/ordinal` to select one occurrence. An unknown key lists the valid choices.

- `--explain` gives the checked text, the source file, symbol, local tags, shared owner, keywords and properties. Look at `declaration.text_derived_keys` for rules inferred by the text grammar. For example, Duplicator's site action comes from its printed line.
- Each instruction gives the checkpoint, binding, consumer, family, operand, projector, regression references, possible effects and ordered terms. For supported continuations `plan.flow` distinguishes a target from a later choice. Read `paths` for cancellation, continuation and completion conditions. These describe current engine paths. They do not settle a disputed ruling.
- `executions` groups known shared dispatches. Its absence does not imply an inert ability. A scoped explanation keeps the whole relevant group. Both of Apprentice Wizard's Genesis keys lead to the same draw. Blaze's key list records evidence order. In play the trail is recorded before the fire resolves.
- `--inventory` returns a JSON object keyed by printing. `declarations` describes the registrations and their types. `instructions` describes occurrences. A declaration may cover several occurrences. A vanilla printing has no instructions. Its characteristic record remains available to `--impact`.
- `--audit-bindings` gives the projector, route, clause count and number of distinct consumers for each binding group as TSV.
- `--audit-custom` checks ownership, reasons, consumers, coverage and scenarios for explicit custom handlers. It currently covers four guarded permissions and Druid's companion rules. See the [hardcode audit](../spec/audit/hardcode-audit.md) for single-use operations and other identity dependencies outside that set.

The version 1 `--analysis` report uses stable identifiers in `occurrences[id].paths`. The review view in `--explain` uses the corresponding [labels](paths.rs). The [Rust reader](../src/analysis.rs) accepts older reports without paths or read timing. Missing fields make no claim about branching or timing. Use `--analysis-diff` to review changes to either field. See [review snapshots](../spec/audit/explanations.json) for Bedrock, Dream-Quest and Riptide.

A key identifies one occurrence by printing, hook and ordinal. An occurrence describes a clause. Several clauses may share one execution. Never use the number of occurrences to infer how many times an effect executes.

Dodge Roll's second occurrence writes Location and emits Move. Permafrost's continuous effect applies Here, listens for Move and can clear Disabled. In the Dodge Roll result, look for `Permafrost#Static/0` in both `may_invalidate.Location` and `may_trigger.Move`. In the Permafrost result, look for `Dodge Roll#AttackResponse/1` under the two reverse relationships.

A candidate tells you what to test. For example, move a disabled minion off Permafrost and check that the held effect expires. Also check a minion that stays on the site. The query cannot establish that the board permits the move or that a Rust handler actually clears the state.

## From a declaration to a checked interaction

The [grant declarations](dsl/cards/minion.rs) use `nearby().other().allies().gain_power(1)`
and `minions().power_at_most(1).control()`. The [binder](catalog.rs) resolves
each printed clause into a `Bound::Grant`. Two consumers use that grant.

- The generator emits `minion_grants`. During a game, [Rust](../src/ecs/layers.rs)
  applies power bonuses using the earlier controllers, then checks power for
  conditional control. Playing a game requires neither a report nor Lean.
- The [projector](abstract_rules.rs) records reads and writes as ordered terms.
  The power grant reads both controllers at `BeforeConditionalControl` and
  writes power. The control grant reads power at `DuringConditionalControl`
  and writes control. A read's `layer` identifies the consuming effect.

`--layer-cycles` and `Analysis::layer_cycles()` find groups of effects that
can feed back through shared resources. Adding to a value also reads its
old value. Each output layer gets its own node. A read without a layer
conservatively feeds every output layer of that occurrence. The scan does
not resolve timing, eligibility or board geometry. A group calls for review
even when [the rules](../spec/authorities.md#layers) give a unique order.

`--layer-rules` prints one tab-separated row per layered write: occurrence, card
type, layer, duration, role, change, resource and inputs. Each input gives its
role, resource, need and read timing. The [ordering check](../verification/models.md#order-of-ongoing-effects)
reads these rows and applies the published layers. An ongoing change to a unit
that declares no layer gets the usual one for its value.

`--board-rules` prints one row per unit whose ongoing effects on types, abilities,
control and power are all typed rules: name, type, attack, defence, whether its
types are printed or an ability, types and rules. The [board model](../verification/models.md#whole-boards)
reads it. A unit with any other effect on those is left out.

Run `cargo test --example codegen` to compare the [compiled grants](analysis/interactions/power_control.rs)
with the terms and pass the bonus and threshold to the [Lean evaluator](../verification/traces/PowerControlTrace.lean).
The [proof](../verification/Sorcery/PowerControl.lean) explains why using
the final controller can produce zero or two answers. The ordered reading
has one. [Rust scenarios](../tests/ongoing_layers.rs) use the same 54 expected
results in both entry orders. The [model boundary](../verification/models.md#power-and-conditional-control)
assumes eligible sources are already known. Additional printings that use
these operations need no separate Lean definition.

## Choices and sequential effects

- [Riptide](dsl/cards/magic.rs) starts with `Cast/0`. `InvalidTarget` cancels.
  With a valid site, `NoEligibleUnit` and `PullAttempted` both continue to the
  draw at `Cast/1`. The [runtime](../src/catalog/zone_choices.rs) waits for a
  legal choice if one is available. See the [open ruling questions](../spec/card-rule-decomposition.md#riptide-innsmouth-dock-and-fire-harpoons).
- `push_each_at_target` samples participants at `ResolutionStart` and legal
  steps at `EachStep`. The [sequence interpreter](../src/catalog/spell_sequences.rs)
  keeps the original IDs and recomputes destinations. The [Scatter tests](../tests/catalog_spell_sequences.rs)
  cover both a newly created unit and a moving border.

## Delayed effects

Dream-Quest writes Disabled with `application: "Begin"` on Cast/0. StartOfTurn/1 requires the same application from Cast/0. The compiler requires exactly one matching origin within the printing with the same subject role and resource. The supported protocol requires a cast listener, a delayed set, and successful scheduling for the next turn. A start listener must precede the application check, with optional clearing afterward. Unsupported branch or scope combinations fail compilation. The report indexes both Disabled and Existence as dependencies of the wake offer. A later Sleep invalidates the old choice even when the selected unit is asleep again.

The runtime stores an application counter on the unit. Every successful sleep gets a new ID. The queued effect and open choice both carry the expected ID. A blocked sleep creates no offer. These IDs are private game state and are not client choice IDs.

## What the compiler computes

1. The [occurrence selectors](../spec/occurrences.tsv) join the [reviewed routes](../spec/clauses.tsv) by card, hook and ordinal. The compiler checks unique ownership, resolves each printed fragment and checks native handler references against the named source file.
2. The [projector](abstract_rules.rs) interprets bound operands and emitted program evidence. Resumable sequences use the same lowered operations as execution, sliced at the boundary between printed clauses. Each ability retains ordered terms, roles, quantities, branches, scopes, durations and conditions. `Native` identifies a Rust consumer. Its effect description comes from the typed rule. Use the occurrence route and its consumer to distinguish native and interpreted effects. The engine no longer exports `CardIr::is_tier2` or the inventory’s `tier2` column.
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
