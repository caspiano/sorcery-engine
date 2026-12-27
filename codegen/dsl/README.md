# Card DSL

Look up a printing by type and Rust symbol in [artifact](cards/artifact.rs), [aura](cards/aura.rs), [avatar](cards/avatar.rs), [magic](cards/magic.rs), [minion](cards/minion.rs) or [site](cards/site.rs). For example, search for `SwivenScout` in the minion file. Run `cargo run --locked --example codegen -- --explain SwivenScout` to see the corresponding selector, runtime consumer and predicted effects. See [the twelve-card walkthrough](../../spec/card-dsl-dx.md) for worked examples.

The `///` header reproduces the catalogue text. Review it against the declaration beneath it. Canonical generation strips one space after each `///` and compares the remaining text line by line. An empty `///` preserves a blank line. Comments carry no dispatch information. Run `cargo run --locked --example codegen -- --refresh-printings` to explicitly refresh headers and the [snapshot](../../cards/printed.rs), then review the diff.

```rust
AmazonWarriors = vanilla,

/// Burrowing, Lethal
PitVipers {
    keywords [Burrowing, Lethal];
},

/// Spellcaster
/// Genesis → Draw a spell.
ApprenticeWizard {
    keywords [Spellcaster];
    from_text;
},

/// Movement +1
///
/// Enemy Avatars within Swiven Scout's range of motion play with their hands revealed.
SwivenScout {
    keywords [Movement(1)];
    encounter_rule => RevealHandInMovementRange;
},
```

Use `= vanilla` for a printing with no rules. Use `= from_text` for a complete text-derived rule, or `from_text;` after printed keywords in a body. For mixed bodies, bind the explicit occurrences and leave only disjoint grammar-supported instructions to `from_text;`. A keyword-only body needs no other instruction. Include counts in `Movement(2)`, `Ranged(1)` and `Lance(3)`. Canonical binding checks the complete keyword list against the catalogue. Use `intrinsic [Provides(&[Fire])];` inside a body for intrinsic behaviour. Place it before any keywords and rules. Intrinsics do not consume a paragraph. A body containing only intrinsic properties and optional keywords must account for all the active rules. A printing can share a rule with another printing of the same kind. For example, `MagicMissiles = shared(Firebolts)` checks that their text and projected bindings agree. With a separate keyword line, put `shared(Source);` after the keyword declaration. The referenced source must have a rule body.

Use `genesis: hook.at(Genesis) => &[LoseLife(4, Controller)];` for a complete ordered hook. Native rules supply their own executable effect and target. Only executable hooks belong in `CardIr`. A native handler can implement a complete rule with an empty hook array. A rule gives a family its selector and operands. The selector uses the [printing snapshot](../../cards/printed.rs), so a second printing with the same instruction can share a rule.

| Declaration | What the family receives |
| --- | --- |
| `tag => operand;` | The printing kind and full text with the typed operand |
| `tag.clauses(&["Trigger/0"]) => operand;` | The default selector with an explicit occurrence key |
| `tag: paragraph => operand;` | The corresponding nonempty line in declaration order, counting an initial keyword group |
| `tag: opening => operand;` or `tag: closing => operand;` | One of two lines when a companion has no separate declaration |
| `tag: turn(paragraph).occurrence("StartOfTurn/0") => operand;` | A turn trigger bound by its printed line with a separate ledger key for evidence |
| `tag: named => operand;` | A reviewed source identity. The four permissions and two avatar deck rules require kind, name and text. Artifact activations use their printing for attribution and their line for execution. |
| `tag: first_sentence => operand;` or `tag: second_sentence => operand;` | One of two sentences separated by a period and space |

For a [scoped policy](families/policies.rs), `tag => operand;` infers evidence only when the printing has one complete `TEXT` occurrence. The inventory reports `single` as its selector, as for Acid Rain. Runtime lookup still uses the exact printing kind and text. A changed, split or ambiguous occurrence needs review. Keep keys explicit for multiple instructions, keyword companions, shared text, reordered clauses or hook-sensitive rules.

Use explicit keys when a rule needs to claim specific [occurrences](../../spec/occurrences.tsv). Multiple occurrences can describe one execution. Keys may be reordered but must match the complete set owned by that binding on that printing. Repeated keys and incompatible turn hooks fail validation. Never repeat printed prose in the occurrence list. The prototype's `---` marker meant an evidence boundary. It is absent from the final grammar and never expressed a condition. Use explicit keys for attribution and a typed continuation for execution.

In a layer operand `this::NAME` refers to the declaring printing. For instance, Grey Wolves uses `NearbyCopies(this::NAME, false)`. Moonsong Talagelum explicitly refers to Grey Wolves because it counts under a different name. Name equivalence during play conveys no extra deck permission.

Run `python3 verification/compile_fail.py` to check diagnostics for invalid private zone access, unbound actors, incompatible selectors, duplicate tags and missing sentence boundaries. The script builds temporary copies offline.

Use `with` after the printing symbol for a physical correction to the catalogue feed. For example, `FootSoldiers with token() = vanilla` marks a token with no ability text. `Skeleton with token().frame(Air).tribe("Undead")` also supplies its frame and subtype. `AzuridgeCaravan with no_printed_tribes()` clears the catalogue tribe list. These nineteen corrections follow name and kind across text changes. They do not consume a paragraph or select an ability.

## Reviewing registrations

Run `cargo run --locked --example codegen -- --inventory` for a read-only JSON object keyed by printing name. Pipe the output through `jq '.["Riptide"]'` for one card. The report keeps two ordered lists for each printing.

* `declarations` records local tags, selector syntax, owning Rust module, destination table and the full Rust type of each registered row, including its selector columns. `explicit_keys` contains only keys present in the declaration. A shared declaration names its owner in `shared_from`.
* `instructions` uses the same occurrence plans as `--explain`, including binding, rule family, projector, consumer, coverage, scenario tests, effects and ordered terms. One Riptide declaration supplies both cast occurrences. List positions do not identify ownership across the two lists.

Use `--audit-bindings` for the existing aggregate TSV.

## Directional abilities

The cost and the effect are independent. For example, these clauses grant a projectile with different payments.

```rust
/// Airborne, Ward
///
/// Tap → Shoot a projectile that deals 4 damage.
Cherubim {
    keywords [Airborne, Ward];
    aim: paragraph => Tap.projectile(4);
},
/// Once on your turn, may just for fun, shoot a projectile that deals damage 1.
FlametongueNewt {
    aim => OncePerTurn.projectile(1);
},
/// Once per game → Throw a projectile that deals 1 damage.
SunspearTribe {
    aim => OncePerGame.projectile(1);
},
```

The [compiler](../aim.rs) binds one plan per source. The same plan supplies offer eligibility, payment, the damage pattern and the [analysis terms](../abstract_units.rs). A player chooses a direction through `Activation::Aim`. A projectile stops at its first collision, a volley hits one unit per occupied location, and a lethal area rotates a printed grid. An activation spends its cost and breaks stealth once, even if the projectile misses. A volley requires an occupied location. A second aimed clause on the same source fails compilation because this choice cannot distinguish them.

## Continuous grants

The [minion declarations](cards/minion.rs) use the engine's [ongoing::Selector](../../src/ongoing.rs). Start with the area and recipients, narrow the group, then apply the grant.

```rust
/// Other nearby Undead allies have +1 power.
DeathKnight {
    grant: instruction => nearby().other().allies().filtered(Filter::Any(Undead)).gain_power(1);
},
```

`other()` excludes the source. `allies()` checks control. `filtered` restricts recipients to minions. Use `Filter::Any(Undead.or(Mortal))` for either tribe, `Filter::Both(Undead, Mortal)` for both, and `Filter::Neither(Undead.or(Mortal))` to exclude both. A control grant can instead use `minions().power_at_most(1).control()`.

## Choices across actions

[Leap Attack](cards/magic.rs) keeps the same ally through both actions. Declining the step still lets the ally strike at its current location.

```rust
/// An ally may take a step, and then it strikes each enemy at its location.
LeapAttack {
    sequence => steps!({
        let ally = choose(AnyAlly);
        ally.may_step();
        ally.strike_each_here(Enemies);
    });
},
```

Use [steps!](sequence.rs) for a resumable sequence. Magic binds on cast and sites bind on Genesis. A separate `then` block marks the second printed clause and can reuse the selected actors. See Joust for a pair of units. The [sequence index](families/resumable.rs) preserves order. The compiler derives replay labels and retains aliases for historical labels.

[Dream-Quest](cards/magic.rs) selects an allied Spellcaster and attaches the delayed choice with `on_applied`. If sleep fails, there is no wake offer. The scheduled offer retains the selected unit ID and the ID of that sleep application. Both must still match when the trigger runs and when the player accepts. A later Sleep cannot satisfy an earlier quest. Accepting wakes the unit before the private search.

## Selection and follow-up effects

Keep selection mechanics local to the rule family. In an explicit `Selection`, `Target(Minion)` requests targeting protections while `Choose(Minion)` selects by predicate. A later damage operation still checks prevention. In the `magic` family use `instruction.untargeted()` for no subject, `instruction.choose(...)` for a choice and `instruction.target(...)` for a target. The historical `targeted` and `immediate_magic` tags also supply cast routing. Check their actual timing against the printed word “target” before reusing them. See [the boost and Ward counterexamples](../../spec/card-rule-decomposition.md#choosing-one-ally).

The [minion declarations](cards/minion.rs) specify where to look, which
cards qualify and when the chooser can stop. Kingswood Poachers uses
`SearchSpellbook.banish(UpTo(3), Beasts)`. Legion of Gall uses
`LookAtCollection.banish(Required(3), AnyCard)`. A search stays within
its original window as cards leave. A required choice ends early when
there are no eligible cards left.

### Movement and drawing

~~~rust
Riptide {
    zone_plan => target(WaterSite).pull_adjacent(AbovegroundUnit).then_draw();
},

InnsmouthDock {
    site_trigger => Here.lure_adjacent(Minion).once_on_your_turn();
},
~~~

These blocks live in [magic](cards/magic.rs) and [site](cards/site.rs) respectively. They share adjacency. Pulling uses force. Luring asks a minion to take its own step. Keep the distinction for Immobile and force-immune units.

Riptide targets a site and chooses a unit later. `Cast/0` owns the pull and `Cast/1` the draw. The engine attempts the pull first. A valid site with no eligible unit leads to the draw. A lost site currently cancels the spell. The [research note](../../spec/card-rule-decomposition.md#riptide-innsmouth-dock-and-fire-harpoons) records open interpretations, oversized and Ward counterexamples. Pendragon Legacy reuses the same draw continuation after `RecycleUniques`. Check zero choices, both draw piles being empty, a successful first operation and an invalidated target separately.

## What a registration guarantees

[The join](traits.rs) checks that every canonical printing has exactly one declaration of the right type. Missing or extra printings, duplicate hook timings and imported script payloads fail compilation. The [printing macro](cards.rs) visits each rule and sends its typed operand to the family that owns its tag. For a supported rule, add the declaration and its tests. A new printing or clause also needs catalogue and review data as described in [compiling cards](../README.md#change-a-card). For a new family, declare the tag and table type once with `cards::register!`, as in the [encounter rules](families/encounter_rule.rs). Unknown tags and duplicate registrations fail compilation. Tables follow declaration order. Movement rules and conditional keywords on the same card follow the printed clauses. A sequence uses its [replay label](sequence.rs) when serialized, so its internal array index can change.

`Program` supplies typed hook operations. Read the [generated effects](../effects.rs) for executable hook operations and static modifiers. Use `catalog::magic::target_spec` for the effective cast selector, including sequence programs. Runtime handlers are indexed by actual clause occurrence in [the specification](../../spec/clauses.tsv). To trace behavior, follow the family through the compiler into the generated tables and runtime mechanics.

See [compiling cards](../README.md) for snapshot refresh, generation and tests. Historical exports with script data remain supported through `--input`.
