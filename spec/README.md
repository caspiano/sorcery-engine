# Engine specification

Rules provenance and machine-checked evidence registers. See the
[integration guide](../docs/integration.md) and
[public action API](../src/actions/types.rs) for how to use the engine.

## Rules and coverage

| Document | Scope |
| --- | --- |
| [Official authorities](authorities.md) | Source precedence, publisher rulings and engine interpretations |
| [Codex coverage](codex.md) | Publisher inventory, block reviews, evidence links and official overrides |
| [Card DSL](../codegen/dsl/README.md) | How each printing declares its rules |
| [Verification](../verification/README.md) | Lean proofs, differential tests and [coverage limits](../verification/limits.md) |

## Evidence registers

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
