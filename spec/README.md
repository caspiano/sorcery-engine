# Engine specification

Use the contracts to determine required behaviour. Internal interface
sketches describe design targets. See the [public action API](../src/actions/types.rs)
and [integration guide](../docs/integration.md) for how to use the engine.

## Contracts

| Contract | Scope |
| --- | --- |
| [Official authorities](authorities.md) | Source precedence, publisher rulings and engine interpretations |
| [World](world.md) | Identity, storage, placement and transactions |
| [Resolution](resolution.md) | Decisions, interruptions, death and disclosure |
| [Ordering](ordering.md) | Trigger precedence, control and continuous modifiers |
| [Combat](combat.md) | Movement, damage and projectiles |
| [Effects](effects.md) | Dispatch, primitive operations and domain ownership |
| [Card DSL](../codegen/dsl/README.md) | How each printing declares its rules |
| [Telemetry](telemetry.md) | Tracing, replay and visibility |

## Evidence

To trace a rule to a test, start with [Codex coverage](codex.md). To trace
a printed ability, match the card, hook and ordinal across the occurrence
and clause tables.

| Register | What to look up |
| --- | --- |
| [Block review](codex-review.tsv) | Scope and verdict for each block in the [publisher inventory](codex.tsv) |
| [Evidence links](codex-links.tsv) | Scenarios and rulings for a specific Codex block |
| [Ruling register](rulings.json) | Official decisions with clause and regression identifiers |
| [Occurrence selectors](occurrences.tsv) | Printed clauses and checkpoints for [semantic analysis](../codegen/analysis.md) |
| [Clause evidence](clauses.tsv) | Reviewed source hashes, routes and test references |
| [Scenario inventory](cases.tsv) | Engine test modules and cases |
| [Action inventory](actions.tsv) | Rust variants, owners and payloads |
| [Verification](../verification/README.md) | Proofs, differential tests and [coverage limits](../verification/limits.md) |

## Audits and investigations

These reports describe the snapshots and experiments reviewed at the time.

- [Catalogue comparison](audit/kairos-comparison.md) compares engine, publisher and Kairos records.
- [Hardcode audit](audit/hardcode-audit.md) tracks where printing identity selects a rule.
- [Rule decomposition](card-rule-decomposition.md) documents tested substitutions and counterexamples.
- [Issue 1](audit/issue-1.md) maps reported fixes and follow-up work to regressions.

## Decision boundary

Applicable provisions include [SET](authorities.md#set), [END](authorities.md#end), [OPEN](authorities.md#open).

Build a StaticScriptRegistry once. During mulligans, request a choice from each
seat that has yet to keep. Then use the current action player for the next
choice, including responses from the other seat. Reject an invalid action without
spending costs. Preserve the seed, deck order, engine revision and ordered actions
for reproducible runs. A dense CardId is local to the catalogue that assigned it.

## Continuous modifiers

Applicable provisions include [STATIC](authorities.md#static), [OWN](authorities.md#own).

[Selectors](../src/ongoing.rs) describe affected units.
For example, `nearby().other().allies().gain_power(1)` reads allegiance at the power
layer. A grant such as `minions().power_at_most(1).control()` waits for that
calculation. Re-evaluation restores the earlier controller before applying bonuses.
[Layer tests](../tests/ongoing_layers.rs) cover both entry orders.

## Reviewing a ruling

Start with the [official rules and FAQ](https://sorcerytcg.com/how-to-play).
Record the source, date, applicable printing and an observable expected outcome.
Add a failing scenario at the closest decision boundary. Exercise legal offers,
refusal, resolution, hidden choices and repeated settlement where applicable.
A scenario verifies its tested conditions. It cannot establish all interactions.
