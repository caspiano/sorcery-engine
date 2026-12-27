# Card DSL author and reviewer walkthrough

During the initial walkthrough I ran the prebuilt compiler with `--check`, `--inventory` and `--explain "<printed name>"` for each [prototype](card-dsl-adoption.md). All 26 instruction rows agreed across the two reports. Five printings had explicit execution groups. An empty `executions` array alone says nothing about whether a card acts. This was an agent inspection. Human reading time, accuracy and missed mutations remain unmeasured.

## What the twelve declarations communicate

| Printing | Answer from the declaration, report and implementation |
| --- | --- |
| [Amazon Warriors](../codegen/dsl/cards/minion.rs) | `= vanilla` produced zero instructions and the [negative test](../codegen/dsl/authoring.rs) rejected a hidden active binding. |
| [Pit Vipers](../codegen/dsl/cards/minion.rs) | `keywords [Burrowing, Lethal]` produced one flag per keyword, each under its own key, and [duplicate keywords fail](../codegen/dsl/keywords.rs). |
| [Apprentice Wizard](../codegen/dsl/cards/minion.rs) | Spellcaster is explicit and `from_text` accounts for both Genesis records through **one** `DrawSpellbook(1)` operation. |
| [Cherubim](../codegen/dsl/cards/minion.rs) | Airborne and Ward sit above `Tap.projectile(4)`, which spends the tap once and deals four at the first eligible collision in the chosen direction, subject to [prevention](../codegen/analysis/interactions/aim.rs). |
| [Bottomless Pit](../codegen/dsl/cards/site.rs) | The [entry hook](../src/hooks/movement.rs) checks the entering minion's surface destination and current Airborne status when resolving the kill, while [ordinary surfacing on the same site](../tests/depth_arrivals.rs) creates no entry. |
| [Sylvan Splendor](../codegen/dsl/cards/aura.rs) | Each copy draws one spell for its controller's Beast or Faerie cast to an affected site and independently dispels itself on a [successful attack](../tests/sylvan_splendor.rs) there, even at zero damage. |
| [Riptide](../codegen/dsl/cards/magic.rs) | The engine targets the water site, requires a choice of eligible adjacent aboveground unit if available, then draws even if none qualify, while [an invalid site cancels both](../codegen/analysis/interactions.rs). |
| [Blaze](../codegen/dsl/cards/magic.rs) | The declaration lists Cast keys 0, 1, 3, 2 for ownership, while the [moving ally](../tests/forced_movement.rs) gains +2 Movement and interception protection this turn, records departures under 2 and burns each unit on the trail for two at stop under 3. |
| [Dream-Quest](../codegen/dsl/cards/magic.rs) | Only the original applied sleep on the chosen allied Spellcaster permits next-start optional waking, private search and shuffle if needed, so [a later sleep](../tests/catalog_zone_choices.rs) cannot restore the offer. |
| [Askelon Phoenix](../codegen/dsl/cards/minion.rs) | Each [fire damage instance](../codegen/analysis/interactions/aim.rs) is replaced once by +1 power this turn, irrespective of the amount, leaving Ward intact. |
| [Duplicator](../codegen/dsl/cards/avatar.rs) | [Matching Unique pairs](../tests/deck.rs), two opening sites and two spells coexist with an inferred [tap to play or draw a site](../tests/catalog_collection_access.rs), though only the first two rules have tags. |
| [Swiven Scout](../codegen/dsl/cards/minion.rs) | The [enemy player's hand becomes public](../src/catalog/minion_drags.rs) while that avatar lies within the active Scout's range of motion, recalculated as [control, movement and sources change](../tests/catalog_minion_drags.rs). |

## Where review needed another file

1. **Show inferred rules next to explicit ones.** Duplicator's `Activated/0` comes from [avatar text recognition](../codegen/core_plans.rs). Its deck row said `Inert` and listed no tests even though deck construction enforces it. Label the source and phase in the review view and link the deck test. The [alternate catalogue fallback](../codegen/prevention.rs) previously hardcoded the Phoenix subject. It now accepts the current printing or a copied subject verified against a registered fire replacement. A test varies the subject and amount independently and rejects unrelated names.
2. **Keep order and conditions visible.** Read `plan.flow.paths` for Riptide's empty and invalid paths. For Blaze, show the owning keys beside each effect and let the author omit the array where ownership is unique. For Sylvan Splendor, expose the two event predicates separately instead of making the attack trigger a boolean on a cast response.
3. **Show the work beyond the declaration.** For a supported operation, add a checked block under [the printing kind](../codegen/dsl/cards/) and gameplay tests. A new canonical printing also needs catalogue data and a [snapshot refresh](../codegen/README.md). For each new reviewed instruction, [analysis](../codegen/analysis.rs) joins [selector and checkpoint](occurrences.tsv) with [consumer and tests](clauses.tsv). Provide a way to preview missing rows before generation. Sequence programs retain their [replay labels](../codegen/dsl/sequence.rs) across table reordering.

## Diagnostic checks

I ran 34 focused tests from the prebuilt compiler test binary. All passed. The [compound fixture](../codegen/compound.rs) compared emitted code and analysis across renamed variants with different sides, target versus choose, optionality, costs and amounts. [Analysis tests](../codegen/analysis.rs) rejected expired or unscheduled sleep links. [Interaction tests](../codegen/analysis/interactions.rs) exercised live pull and projectile outcomes and rejected a backwards continuation with `invalid execution order from Riptide#Cast/1 to Riptide#Cast/0`.

The initial walkthrough inspected the [compile-fail fixtures](../verification/compile_fail.py) and gameplay tests separately. The subsequent verification run rejected all nine invalid forms with the expected diagnostics. A duplicate aim fixture expects a Rust duplicate-name error. Prefer a message explaining that the activation cannot distinguish two aims. At inspection, `--explain DreamQuest` panicked, while `--explain Dream-Quest` succeeded.

## After the query changes

Both `--explain` and `--impact` now accept either spelling and an optional occurrence key. I compared `DreamQuest` with `Dream-Quest` for both commands, with and without `#StartOfTurn/1`. The outputs matched. Invalid keys list available instructions. For vanilla Amazon Warriors, impact retains the characteristics row `Amazon Warriors#-` while the explanation lists zero instructions.

`--explain Duplicator` now links the source file and symbol to its two tags and identifies `Activated/0` in `declaration.text_derived_keys`. The deck row still uses the historical classification. With `--explain 'ApprenticeWizard#Genesis/1'`, `selected_key` identifies the single requested instruction. Its execution still shows both keys sharing one draw. The declaration always describes the whole printing.
