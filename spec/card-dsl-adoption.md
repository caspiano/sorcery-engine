# Card DSL adoption and verification

The engine baseline is `07a7b0b`, with companion app `2216d3d6` and Rust 1.97.1. The baseline comparison uses a Git archive because the working tree already contained changes. See the [authoring guide](../codegen/dsl/README.md) for syntax and [query guide](../codegen/analysis.md) for inspection.

## What is integrated

Every printing has one checked declaration. Every printed occurrence has a family and a projection. A supported combination can reuse existing operations without adding a registration list, handler or projection case. A new canonical printing still needs catalogue data, reviewed occurrence and clause records, regeneration and gameplay tests. A new operation may need a native implementation and a matching semantic projection.

| Stage | Evidence and limits |
| --- | --- |
| 0. Baseline and review | [Twelve examples](card-dsl-dx.md) cover 26 instructions. The walkthrough and mutation tests exercise the compiler. A timed study with human reviewers remains open. |
| 1. Registration | 1,186 declarations replace 1,081 separate registration calls. [The registry](../codegen/dsl/cards.rs) collects 1,104 rows across 200 tags, including 19 physical corrections. The compiler uses declaration order and stable sequence replay labels. |
| 2. Authoring | No legacy declarations remain. The modes are 1,033 bodies, 59 keyword-only, 37 vanilla, 28 text-derived, 16 intrinsic and 13 shared. 264 printings assert keywords. The compiler no longer maintains per-printing hook summaries or tier flags. |
| 3. Ownership | [Checked bindings](../codegen/dsl/authoring.rs) and the [occurrence ledger](occurrences.tsv) supply the keys. 168 registrations specify keys explicitly. A key identifies evidence and never executes an effect. |
| 4. Shared operations | [Typed bindings](../codegen/printed_rules.rs) feed generation and projection. [A synthetic card](../codegen/compound.rs) varies costs, damage, recipients, targeting and optionality. [Step and path information](../codegen/flow.rs) covers 74 instructions. Other operations use their family-specific payloads. |
| 5a–g. Six groups | [Rule classification](../codegen/rule.rs) covers 633 passive, 440 triggered, 305 cast, 167 activated, 36 policy and 25 replacement occurrences. Eight more use the audited custom form. Specialized analysis functions and native handlers remain. |
| 6. Inspection and release | [Explanations](audit/explanations.json), impact, inventory and the two audits are available. The subsequent catalogue corrections changed five cards. Retiring the compatibility tables preserved the corrected semantic analysis. The engine and companion ledgers now use the refreshed source hashes. |

The 1,614 occurrences comprise 1,610 conservative projections and four historical `Inert` deck rows. Duplicator, Pathfinder, Grey Wolves and Relentless Crowd still have enforced deck constraints. The analysis includes another 37 characteristic records. A projection describes possible reads, changes, choices and events. It cannot establish reachability.

The [identity audit](hardcode-audit.md) distinguishes remaining source guards, object references, compatibility data and single-use native operations. The [rules investigation](card-rule-decomposition.md) records which substitutions passed, failed or need adjudication. See [the inventory](../codegen/dsl/README.md#reviewing-registrations) for the owner, selector, operand type, consumer and associated tests of each binding.

## Evidence and interpretation

Measured on Darwin arm64 with the same locked offline command and a fresh target per build, `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo check --example codegen --locked --offline` took 8.26 s at baseline and 10.12 s after migration. An immediate unchanged repeat took 0.03 s in each case. The cold check was slower in this pair. A single run per revision under varying machine load cannot estimate a typical slowdown.

| Physical lines in the 27 `codegen/abstract_*.rs` modules | Baseline | Current |
| --- | ---: | ---: |
| Functions taking a card, slots, bound rule, program evidence or binding context | 4,268 | 3,948 |
| Other production functions including helpers | 10,166 | 10,239 |
| Other production lines | 370 | 374 |
| **Production** | **14,804** | **14,561** |
| Test-only items | 2,011 | 2,083 |
| **Total** | **16,815** | **16,644** |

The count uses inclusive Rust item spans, starting with the first attribute of each top-level `#[test]` or `#[cfg(test)]` item. The old estimate of 1,755 lines counted only module bodies named `tests`. The context split is structural. Dispatch and semantic translation often occur in the same function. A manual baseline sample isolated 45 lines of pure lookup. The totals cannot measure duplication or account for code moved into other modules.

Three design references informed the review. [Catala](https://arxiv.org/abs/2103.03198) keeps formal rules traceable to source material. [Composing contracts](https://doi.org/10.1145/351240.351267) motivates giving a composition more than one interpretation. [Cognitive dimensions of notations](https://web.engr.oregonstate.edu/~burnett/CS589and584/CS589-papers/CogDimsPaper.pdf) suggests looking for hidden dependencies. Here those include inferred instructions and separate evidence rows. These are design precedents. The table, analysis and gameplay checks below test this particular implementation.

## Acceptance criteria by stage

The following criteria record the migration design and review questions. The status table above records what shipped in the candidate. The proposed flat set of 18 operations, a universal selector algebra and arbitrary lexical references remain design experiments. The implemented DSL uses typed operations where the engine supports them and preserves native routes elsewhere.

## Invariants for every migration change

- Preserve catalogue order, printing identity, public types, runtime dispatch, prompts, replay, generated bytes and occurrence keys. A printing can have many clauses and several clauses can share an execution.
- Give each executable binding one owner. Reject missing and duplicate owners. Compare old and new output in tests or separate builds only. Never execute both paths in a game.
- Preserve analysis coverage, term order, recipients, guards, scopes, bounds, durations, application links, visibility, event sources and clause attribution. No fallback to a less precise summary to force a match.
- Keep printed comments for human review. Changing a comment cannot select a handler or change gameplay. Catalogue updates and gameplay corrections get separate reviews under the [authority policy](authorities.md).
- Keep the compiler build-time only. Do not add a runtime interpreter, solver, external grammar or new public wire format to complete adoption.

## 0. Establish evidence and test the design

- Record the engine and optional app revisions, toolchain, working tree state and baseline checks below. Inventory each tag, selector, operand type, consumer, projected facts, printing count and regression test. Identify shared rules, name-bound exceptions and remaining opaque handlers.
- Separate reusable semantics, dispatch, duplicated translation and tests when measuring code. At the starting revision there are 1,186 declarations and 16,815 lines across 27 `codegen/abstract_*.rs` files, including 2,011 lines of test-only items. Record both production and test counts. Do not promise a particular line reduction.
- Prototype the following examples against the existing binder. Compare predicted behaviour with the indicated cases. Include compile failures for illegal forms. Keep the syntax provisional until the examples work.

| Printing | Question the prototype must answer |
| --- | --- |
| Amazon Warriors | Can the compiler prove it has no active clause? |
| Pit Vipers | Are both keywords explicit and applied once? |
| Apprentice Wizard | Does the compositional grammar cover every declared text-derived instruction? |
| Cherubim | Can a reviewer distinguish two keywords, tap cost and four projectile damage? |
| Bottomless Pit | When are arrival, region and Airborne checked? Does ordinary surfacing count? |
| Sylvan Splendor | Do both triggers keep independent conditions and sources? |
| Riptide | Which object is targeted? What happens with no pull or an invalid site? |
| Blaze | Can printed and execution order differ without losing ownership? |
| Dream-Quest | Can a later sleep incorrectly authorize the original wake offer? |
| Askelon Phoenix | Does replacing fire damage suppress the original damage exactly once? |
| Duplicator | Can deck legality, opening setup and play abilities coexist? |
| Swiven Scout | Who can observe which hand and under what spatial condition? |

- Compare current and proposed forms in a timed review. Ask reviewers to identify trigger, cost, target, choice, condition timing and outcome. Seed changes to ally/enemy, target/choose, mandatory/optional and success dependencies. Record accuracy, missed mutations, median time and files opened. Use five seconds as an aspiration for simple cards. Revise any form that consistently hides mistakes.
- Record unresolved rules separately. Preserve the engine's existing Riptide behaviour for migration. A valid water site with no eligible unit still offers a draw. An invalid site ends resolution. Review the draw interpretation and oversized-unit eligibility against publisher sources independently.

**Exit** — A reproducible baseline, an inventory covering every binding, and twelve reviewed examples with expected results and unresolved questions listed.

## 1. Register each printing once

- Replace the per-printing macro exports in `codegen/dsl/cards.rs` with flat declaration lists grouped by the existing six printing kinds. These kinds are separate from the six behaviour groups in stage 5. Use flat repetition across siblings and bounded expansion within a card.
- Convert declarations mechanically in catalogue order. Keep the registered operands typed during conversion. Move shared helpers and physical printing corrections out of manual lookup lists before deleting those lists. Preserve named constants for genuinely shared rules.
- Check a one-to-one match of canonical names and kinds. Compare inline `///` text with catalogue text, preserving blank lines and documenting whitespace normalization. Show the printing and first differing line on drift. Support explicit refresh with a reviewable diff. Ordinary generation and checks must never silently bless edits.
- Require a body or an explicit vanilla, shared or text-derived declaration. Reject active vanilla clauses, incomplete grammar coverage, silently empty declarations and conflicting slots. Allow keywords and explicit rules alongside text-derived clauses when ownership is disjoint.
- Build an instruction index by kind and printed instruction. Try the compositional grammar, indexed line, full text, then guarded name exceptions. Deduplicate identical rules. Diagnose conflicting matches with both printing names. Exercise Blizzard and Sandstorm plus a deliberately conflicting fixture.
- Run canonical and synthetic inputs through the same binder. Keep historical input conversion at ingestion. Verify guarded name bindings, changed text, spliced abilities and duplicate slots. Add initial inspection output showing printing, occurrence and owner.

**Exit** — No per-printing macro or manual family list is needed to add a supported card. Every existing occurrence has an owner and the migration checks pass.

## 2. Move compiler bookkeeping out of card definitions

- Classify existing bracket properties into keywords, passive rules, executable instructions and compatibility metadata. Express keywords inside bodies. Replace raw Rust string payloads with typed values and reject invalid combinations.
- Audit all eleven historical flags against `codegen/effects.rs` and consumers. Derive `CardIr` fields from declarations. Keep site casting and trigger ordering independent of historical summary operands.
- Compare every printing's emitted flags, empty representation, tier classification, cost and keyword masks. Test historical script inputs independently of canonical declarations.

**Exit** — No compatibility-only flags or executable string payloads remain in canonical card declarations. Review generated effects against the executable rules and verify the resulting analysis.

## 3. Bind clauses structurally

- Replace duplicated prose selectors, numbered source lines and redundant kind wrappers with ordered instructions. Derive occurrence assignments from the existing ledger. Use an explicit boundary only where grouping is ambiguous. A boundary attributes evidence and has no runtime control-flow meaning.
- Support explicit occurrence keys for reordered clauses, companion clauses and shared executions. Validate key existence, expected hook, cardinality and ownership. Reject missing, repeated or ambiguous mappings with the card and conflicting keys.
- Test Blaze's ordering, Riptide's separate pull and draw, a combined Genesis/Deathrite rule and a delayed search with a shuffle. Verify that splitting evidence never repeats a cost or an effect.

**Exit** — No duplicated clause prose in declarations. The [occurrence ledger](occurrences.tsv), [clause evidence](clauses.tsv) and exported semantic records retain their baseline contents.

## 4. Prove shared lowering on a small slice

- Define typed rules for the six behaviour groups plus an audited custom form. Bind them to ordered operations and retain the printing, occurrence and instruction origin of every operation. Keep source identity separate from controller, owner and acting player.
- Start with selection, mutation, movement, zone, branching and scheduling operations needed by the corpus. Treat the proposed 18 primitives as a design experiment. For each operation document inputs, legality, timing, results, failure behaviour, runtime encoding and emitted analysis terms. Add operations only when examples require them.
- Compose typed selectors from entity kind, controller, tribe, keywords, location and region. Normalize predicates at build time. Distinguish intersection, union and exclusion. Reject incompatible selectors, unauthorized hidden reads and implicit conversions between targeting and choosing.
- Resolve references to typed declarations in lexical scope. Track entities, locations, event participants, captured values and status applications independently of declaration order. Test renaming, unrelated inserted bindings, out-of-scope references, invalid reuse and stale applications. Map identities back to existing report roles.
- Specify event eligibility, resolution guards and continuous conditions separately. Distinguish a snapshot from a later live read. Document source departure, disabled sources, cancellation, suspension and already queued effects against [ordering](ordering.md) and [resolution](resolution.md).
- Define ordinary sequencing, mandatory attempts, skipped impossible steps, success-dependent continuation, optional player decisions and invalidated targets. Specify the default for each operation. Reject ambiguous chains. Choose one spelling when two forms would have identical meaning.
- Compile Cherubim and Riptide through both emitters in isolated tests. Reuse the existing directional plan in `codegen/aim.rs` where possible. Compare generated entries and every field of ordered `domain::Term` values with the baseline. Keep typed predicates internal until an explicit analysis change is reviewed.
- Add a synthetic card combining supported instructions with different costs and amounts. Require the runtime and analysis to reflect each mutation without a new special case.

### Riptide in the current DSL

~~~rust
Riptide {
    zone_plan => target(WaterSite).pull_adjacent(AbovegroundUnit).then_draw();
},
~~~

The prototype's `---` separated evidence. The current declaration needs no separator. The two operations own `Cast/0` and `Cast/1` in that order. The target is the water site. The engine requires a choice when a unit is eligible, skips the pull when none qualify and cancels both steps when the target becomes invalid. See [the open rules questions](card-rule-decomposition.md#riptide-innsmouth-dock-and-fire-harpoons).

**Exit** — Two real cards and the synthetic variant preserve runtime and analysis output. Record how many cases need specialized handling and document why.

## 5. Migrate behaviour one group at a time

For each group, create a reviewable change or split it by related operands. Inventory the current registrations and projection arms, migrate their declarations and fixtures, compare outputs, transfer ownership, then remove only the superseded code. Keep mixed cards valid throughout. Report remaining specialized bindings by group after each change.

| Task | Scope and concrete acceptance checks |
| --- | --- |
| 5a Activated | Convert aim, unit, artifact and site activations. Share payment and eligibility rules. Test Tap, once-per-turn and once-per-game variants, disabled sources, stealth, invalid directions, misses and exactly one payment. Compare `tests/catalog_unit_projectiles.rs`. |
| 5b Passive | Convert continuous modifiers, permissions, restrictions, grants, terrain and bearer effects. Infer layers from effect semantics. Test overlapping grants and prohibitions, control changes, disabled sources, reactivation and expiry with `tests/ongoing_layers.rs` and `tests/abilities_layer.rs`. |
| 5c Cast and plan | Convert immediate, targeted, zone, allocation and resumable plans. Separate selection from commitment, preserve cost and prompt order, and distinguish forced movement, private inspection, transfer and shuffle. Test all Riptide branches and Dream-Quest's original sleep, replacement sleep, declined wake, removed target and replay in `tests/catalog_zone_choices.rs`. |
| 5d Triggered | Convert Genesis, Deathrite, entry, departure, turn and combat triggers. Capture event participants and evaluate guards at the correct checkpoint. Test Bottomless Pit on entry, summoning, Airborne, Ward and ordinary surfacing. Test simultaneous triggers and source departure with `tests/depth_arrivals.rs` and the site and minion trigger suites. |
| 5e Replacement | Convert prevention and replacement rules. Preserve original source, affected object, ordering and event consumption. Test Askelon Phoenix with fire and non-fire damage, overlapping prevention, repeated application and absence of duplicate damage events. |
| 5f Deck, setup and traps | Convert deck constraints, starting resources, registration and trap costs. Test Duplicator's main piles and Casual Collection independently, opening setup, reveal timing, reactivation discounts and source identity with `tests/deck.rs` and `tests/trap_reactivation.rs`. |
| 5g Integration | Exercise mixed groups, shared text, reordered clauses and custom handlers. Check live gameplay against static predictions for movement, damage, draw, delayed effects and zone changes. Compare full reports and rerun composition and release checks. |

- Centralize existing secondary consequences where already modeled, including activation restrictions, construction keywords, prevention, death and equipment movement. Put newly discovered missing facts in the follow-up queue.
- Give every irreducible custom rule a typed payload, justification, precise analysis implementation, owner and regression scenario. Review repeated custom patterns for extraction. Fail on unresolved or silently weakened coverage.
- Remove legacy branches only when their last binding has moved. Track remaining manual projections by reason. Keep useful shared logic and tests regardless of file count.

**Exit** — All six groups are migrated, every exception is auditable, zero legacy bindings remain, and a new combination of supported operations needs no new projector.

## 6. Finish reviewer tools and release

- Complete `--explain <card>` using bound rules and origins. Show printed text, occurrence keys, selected objects, legality checks, skipped and conditional effects, emitted runtime bindings and analysis facts. Snapshot Riptide, Dream-Quest and a custom rule. Label possibilities separately from actual execution.
- Complete `--audit-custom` with deterministic ordering, reasons, coverage and test references. Verify missing entries fail review. Confirm that no legacy fallback remains.
- Update the authoring and analysis guides, examples, regeneration instructions and diagnostics. Remove obsolete adapters and references. Repeat the review experiment and report accuracy, time, affected files, compiler timing, remaining custom cases and code size by responsibility.
- Run the full verification sequence on a committed candidate. Check the standalone release archive independently of the app. Record revisions, commands, results, unresolved interpretations and any external checks unavailable locally.

**Exit** — A maintainer can author, inspect, regenerate and test a new supported card using the published guide. All compatibility gates pass.

## Verification and recovery

**Existing evidence issue.** The unmodified baseline and the candidate both have 27 stale `source_sha256` entries across `src/catalog/genesis_zones.rs` (9), `src/deck.rs` (1) and `src/sites/play.rs` (17). The recorded hashes predate the changes to blind Atlas play and Duplicator collection validation. A passing `--check` compares generated files and cannot certify these digests. The byte-preserving candidate left them intact. The subsequent catalogue corrections synchronized these reviewed digests in the engine and companion ledgers.


Run from the engine root on a clean baseline before modifying the compiler. Retain the same temporary directory and baseline commit across comparisons. Pin the sibling application revision when available.

~~~sh
set -eu
baseline=$(mktemp -d)
git rev-parse HEAD > "$baseline/revision"
cargo run --locked --example codegen -- --analysis > "$baseline/analysis.json"
cargo run --locked --example codegen -- --check
cargo test --locked --example codegen
sh codegen/tests/composition.sh
time cargo check --locked --example codegen
~~~

Repeat the checks above except baseline capture on every migration change. Compare like-for-like clean and incremental timings. Also run the following checks. The diff command emits JSON even when differences exist, so inspect its contents explicitly.

~~~sh
cargo run --locked --example codegen -- --analysis-diff "$baseline/analysis.json" > "$baseline/diff.json"
python3 -c 'import json,sys; sys.exit(json.load(open(sys.argv[1])) != {"added": [], "removed": [], "changed": {}})' "$baseline/diff.json"
git diff --exit-code "$(cat "$baseline/revision")" -- src/generated cards/printed.rs spec/clauses.tsv spec/occurrences.tsv
git ls-files --others --exclude-standard -- src/generated
~~~

Require an empty untracked-file list. The [analysis comparison](../codegen/analysis/query.rs) ignores evidence-only changes to consumer paths and test names. Check ledgers and application exports separately. Run the following app check at baseline and after each change when the matching sibling checkout is present. Record any pre-existing divergence before comparing results.

~~~sh
cargo run --locked --example codegen -- --app ../sorcery --check
~~~

For each family run the focused gameplay cases and full engine suite. Run the archive check on committed family milestones and the final candidate. It archives HEAD and cannot verify uncommitted edits.

~~~sh
cargo test --locked
python3 -B verification/compile_fail.py
python3 -B verification/evidence.py
sh verification/release.sh
~~~

If a comparison fails, isolate the first changed printing and occurrence. Compare its bound operands, emitted tables and terms. Add a regression case before fixing the translation. Keep the last verified owner active until the replacement passes. If already merged, revert the affected migration slice with its adapters together. Never regenerate the baseline just to clear a difference. Rebase it only after reviewing a separate intentional behaviour or evidence change.

## Follow-up work

Keep intentional changes to analysis reports separate from equivalence work.

- [ ] Audit missing settlement effects for untap, carried equipment, prevention and death. Require before/after analysis diffs and matching gameplay regressions.
- [ ] Publish typed predicates alongside existing condition text with an explicit schema compatibility plan. Test branch compatibility, visibility, invalid references, application identity and hidden-information boundaries.
- [ ] Evaluate transitive impact queries, bounded fixpoint analysis, negative dependency checks and trigger or replacement cycles against known examples and false positives.
- [ ] Expand interaction tests that compare observed state changes and events with predicted effects. Record where conservative predictions are expected.
- [ ] Evaluate source-level execution traces, bounded symbolic checks and Lean export separately, using one delayed or hidden-information example before expanding scope.
