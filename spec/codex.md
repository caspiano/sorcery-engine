# Codex coverage

The [publisher’s Codex](https://sorcerytcg.com/codex) snapshot from 30 December
2026 has 217 entries and 69 subsections. [The inventory](codex.tsv) keeps each
section’s URL, content hash, ordered block identifiers and diagram identifiers.
Its 1,274 blocks include 36 diagrams. Headings, examples and non-engine
material remain visible.

[Evidence links](codex-links.tsv) connect a particular block to a
[registered scenario](cases.tsv) or an [official decision](rulings.json).
A decision must cite the same section and its examples must resolve through
the [clause index](clauses.tsv). Each block counts once regardless of the
number of scenarios. A link demonstrates a tested aspect of the block.
A block can contain several obligations. An unlinked block may already have
tests that need review. Neither count is a percentage of engine correctness.

## Review on 30 December 2026

[The block review](codex-review.tsv) classifies every block in all 286 sections
and describes the specific behavior under test. A row can cover several blocks
that express the same rule. Of the 1,274 blocks, 128 provide context and
10 cover external matters such as physical supplies and tournament policy.
The other 1,136 have executable evidence across 278 sections. These links
include all 36 diagrams and both optional tournament rules. The eight
sections without engine rules contain introductory text, elemental themes,
collecting information and player guidance.

Of the 1,136 rule blocks, 1,129 follow the Codex text and seven follow
other official sources (see [differences between publisher sources](authorities.md#differences-between-publisher-sources)).
The audit counts a block once even when its examples exercise several cards,
both seats or every square.

A passing scenario covers only the conditions it exercises. The
[Maze Minotaur tests](../tests/codex_foundations/travel.rs), for example,
check each portion of a Giant during a move, attack, push or teleport.
[Generated games](../tests/properties/rules.rs) also compare the two
seats with the board rotated. See [verification limits](../verification/limits.md)
for what these checks leave open.

## Review statuses

Use `tested` when the listed checks pass, `red` for a reproduced failure,
`partial` when the evidence leaves an obligation open and `gap` for an
executable rule without a check. Use `override:<decision>` only when the
linked test also appears in a ruling from a distinct publisher source.
Use `context` for explanatory material and
`external` for rules outside the engine. Results reflect the recorded
review. Re-run the tests to check the current implementation.

## Reproduce the audit

Run from the repository root.

```sh
python3 verification/evidence.py --engine-gaps
python3 verification/evidence.py --codex-gaps
python3 verification/evidence.py --run-codex --require-engine
python3 verification/evidence.py --run --require-engine
python3 -m unittest discover -s verification
```

Use `--engine-gaps` to see open rules and publisher overrides. The
`--require-engine` check fails on open rules and allows documented
overrides with matching evidence. It also checks the reverse direction.
Every registered test in a `codex_*` suite must link to a reviewed block.
The full release run checks executed scenarios too. The snapshot tests
check every diagram individually. Use `--codex-gaps` to list all unlinked blocks, including
context and external rules. The stricter `--require-codex` fails on any
missing link. The `--run-codex` option runs linked scenarios and examples
of linked decisions. Use `--run` for every registered scenario and the full
Rust suite. The following command runs the Codex and property suites with a fixed seed.

```sh
PROPTEST_RNG_SEED=20261230 cargo test --locked --features ecs-replay --no-fail-fast \
  --test codex_foundations --test codex_damage --test codex_movement \
  --test codex_story --test properties
```

Use these commands to compare the current publisher page and locate candidate implementation paths.

```sh
curl -fsSL https://sorcerytcg.com/codex -o /tmp/codex.html
python3 verification/codex.py /tmp/codex.html /tmp/codex.tsv
diff -u spec/codex.tsv /tmp/codex.tsv
python3 verification/codex.py /tmp/codex.html /tmp/review.tsv --review
```

The review export lists each block’s position within the section, its kind,
explicit card references, candidate native or program handlers and current
evidence. Positions start at one. New and changed sections have
their evidence column cleared in the export so an edit cannot silently inherit
an earlier review. The inventory diff also shows deleted sections. A card name can lead to unrelated hooks.
For general rules without examples, search for the underlying mutations.
Review changed sections even when their block identifiers survived the edit.
Update the checked-in inventory and snapshot tests together after review.

## Reviewing a rule

1. Read the section, applicable FAQ and card text in [authority order](authorities.md).
   Separate the rule into conditions, timing, effects and exceptions.
2. Follow each caller through resolution, including pending choices, triggers,
   costs, copies and state-based checks. Compare offers with execution.
3. Exercise the public action where possible. Include a control case and
   verify when the state changes. For universal rules, also consider a
   [property over generated games](../tests/properties/rules.rs).
4. Register the test in `cases.tsv` and link the exact block in `codex-links.tsv`.
   Update the scope and result in `codex-review.tsv` after running the test.
   For card rulings, also record the decision and its executable clause.
   Review handler names and source digests before running the checks above.
