# Engine specification

The contracts describe required behaviour. Internal interface sketches are design
targets. Consult the [public action API](../src/actions/types.rs)
and tests for the implementation in this snapshot.

| Contract | Scope |
| --- | --- |
| [Official authorities](authorities.md) | Edition, pinpoint citations and open interpretations |
| [World](world.md) | Identity, storage, placement and transactions |
| [Resolution](resolution.md) | Decisions, interruptions, death and disclosure |
| [Ordering](ordering.md) | Trigger precedence, control and continuous modifiers |
| [Combat](combat.md) | Movement, damage and projectiles |
| [Effects](effects.md) | Dispatch, primitive operations and domain ownership |
| [Card DSL adoption](card-dsl-adoption.md) | Migration status, invariants and verification |
| [Authoring walkthrough](card-dsl-dx.md) | Twelve printings, implicit rules and reviewer diagnostics |
| [Catalogue comparison](kairos-comparison.md) | All engine cards, Kairos and publisher records, printing differences and gameplay probes |
| [Hardcode audit](hardcode-audit.md) | Where printing identity still selects a rule and how to repeat the checks |
| [Rule decomposition](card-rule-decomposition.md) | Tested substitutions, publisher rulings and counterexamples |
| [Action inventory](actions.tsv) | Rust variants, owners and payloads |
| [Ruling register](rulings.json) | Official decisions with clause and regression identifiers |
| [Occurrence selectors](occurrences.tsv) | Printed clauses and checkpoints for [semantic analysis](../codegen/analysis.md) |
| [Clause evidence](clauses.tsv) | Reviewed source hashes, routes and test references |
| [Scenario inventory](cases.tsv) | Engine test modules and cases |
| [Telemetry](telemetry.md) | Tracing, replay and visibility |
| [Formal models](../verification/README.md) | Proved properties and differential tests |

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
