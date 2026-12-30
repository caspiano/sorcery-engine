# Codex coverage

The [publisher’s Codex](https://sorcerytcg.com/codex) snapshot from 30 December
2026 has 217 entries and 69 subsections. [The inventory](codex.tsv) keeps each
section’s URL, content hash and ordered block identifiers. Its 1,274 blocks
include 36 diagrams. Headings, examples and non-engine material remain visible.

[Evidence links](codex-links.tsv) connect a particular block to a
[registered scenario](cases.tsv) or an [official decision](rulings.json).
A decision must cite the same section and its examples must resolve through
the [clause index](clauses.tsv). Each block counts once regardless of the
number of scenarios. A link demonstrates a tested aspect of the block.
A block can contain several obligations. An unlinked block may already have
tests that need review. Neither count is a percentage of engine correctness.

## Initial review on 30 December 2026

The 182 linked scenarios reach 116 blocks in 68 sections across 65 top-level
entries. Of the 1,158 unlinked blocks, 328 name a card with a matching engine
handler. The remaining 830 need a search by rule or a review of whether they
describe executable behaviour. Counts can change as the registers grow.

## Reproduce the audit

Run from the repository root.

```sh
python3 verification/evidence.py --codex-gaps
python3 verification/evidence.py --run-codex
python3 verification/evidence.py --run
python3 -m unittest discover -s verification
```

The first command lists missing block IDs by section. The second runs the linked
scenarios, including all examples of each linked decision. The third checks
every registered scenario against the full Rust suite. The optional
`--require-codex` flag fails on any missing link, including headings. Keep
those gaps open until their relevance has been reviewed. Linking a nearby
test merely to make the check pass would obscure the gap.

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
   For card rulings, also record the decision and its executable clause.
   Review handler names and source digests before running the checks above.

## Paths examined

| Rule | Resolution path and regression boundary |
| --- | --- |
| Geometry | All 400 ordered pairs of squares on the standard board check adjacency, borders, nearby squares and corners. |
| Carrying | Ordinary banishment releases riders and equipment. The Void, oversized occupants, Holy Water, Golgor and Yog-Sothoth now use that path. Disintegrate explicitly includes cargo. |
| Untap | Turn, trigger, spell and ability paths converge on `GameState::untap_at`. Rhitta Gawr prevents an attempt before a pending skip can be spent. |
| Stealth | `finish_action` settles control after a completed action. Infiltrate tests exercise attacks, projectile hit and miss, and paying Break Stealth with Asmodeus, Frozen Horror and Aria Wraith. |
| Ward | Ongoing effects clear a disabled site’s Ward, including Blightstone. Separate tests exercise disabled minions, hostile targeting and friendly targeting. |
