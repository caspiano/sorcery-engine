# Card DSL

Look up a printing by type and Rust symbol in [artifact](cards/artifact.rs), [aura](cards/aura.rs), [avatar](cards/avatar.rs), [magic](cards/magic.rs), [minion](cards/minion.rs) or [site](cards/site.rs). For example, search for `SwivenScout` in the minion file.

```rust
SwivenScout [] {
    encounter_rule: minion(TEXT) => RevealHandInMovementRange;
},
```

The brackets declare properties and hook timings. The body gives a family its selector and operands. Here the [encounter index](families/encounter_rule.rs) expands `cards::SwivenScout!(encounter_rule)` into a rule for the printed minion instruction. The selector reads `TEXT` or a numbered line from the [generated printing snapshot](../../cards/printed.rs). Matching uses the instruction, so another printing can share a rule.

## Directional abilities

The cost and the effect are independent. For example, these clauses grant a projectile with different payments.

```rust
Cherubim [Continuous, Ability] {
    aim: minion(LINE_2) => Tap.projectile(4);
},
FlametongueNewt [Continuous, Ability] {
    aim: minion(TEXT) => OncePerTurn.projectile(1);
},
SunspearTribe [Continuous, Ability] {
    aim: minion(TEXT) => OncePerGame.projectile(1);
},
```

The [compiler](../aim.rs) binds one plan per source. The same plan supplies offer eligibility, payment, the damage pattern and the [analysis terms](../abstract_units.rs). A player chooses a direction through `Activation::Aim`. A projectile stops at its first collision, a volley hits one unit per occupied location, and a lethal area rotates a printed grid. An activation spends its cost and breaks stealth once, even if the projectile misses. A volley requires an occupied location. A second aimed clause on the same source fails compilation because this choice cannot distinguish them.

## Choices across actions

[Leap Attack](cards/magic.rs) keeps the same ally through both actions. Declining the step still lets the ally strike at its current location.

```rust
LeapAttack [Continuous, Target(Domain::Unit)] {
    sequence => spell! { LeapAttack {
        let ally = choose(AnyAlly);
        ally.may_step();
        ally.strike_each_here(Enemies);
    }};
},
```

Use [spell! or genesis!](sequence.rs) for a resumable spell or site trigger. A separate `then` block marks the second printed clause and can reuse the selected actors. See Joust for a pair of units. The [sequence index](families/resumable.rs) preserves order. The compiler derives replay labels and retains aliases for historical labels.

[Dream-Quest](cards/magic.rs) selects an allied Spellcaster and attaches the delayed choice with `on_applied`. If sleep fails, there is no wake offer. The scheduled offer retains the selected unit ID and the ID of that sleep application. Both must still match when the trigger runs and when the player accepts. A later Sleep cannot satisfy an earlier quest. Accepting wakes the unit before the private search.

## Selection and follow-up effects

For unit selections, `Target(Minion)` checks visibility and resolves an
enemy's Ward before the effect. `Choose(Minion)` uses the selection
predicate without that targeting step. Damage prevention still applies
when a later operation deals damage.

The [minion declarations](cards/minion.rs) specify where to look, which
cards qualify and when the chooser can stop. Kingswood Poachers uses
`SearchSpellbook.banish(UpTo(3), Beasts)`. Legion of Gall uses
`LookAtCollection.banish(Required(3), AnyCard)`. A search stays within
its original window as cards leave. A required choice ends early when
there are no eligible cards left.

In the [magic declarations](cards/magic.rs), Riptide uses
`PullIntoWater.then_draw()` and Pendragon Legacy uses
`RecycleUniques.then_draw()`. The two clauses share one cast. Only
the second clause declares a draw. Test the empty first choice as well
as a successful pull or recycle, including the mandatory draw when both
decks are empty.

## What a registration guarantees

[The join](traits.rs) checks that every canonical printing has exactly one declaration of the right type. Missing or extra printings, duplicate hook timings and imported script payloads fail compilation. The [printing macro](cards.rs) rejects unused rule arms. When adding a family operand, register its tag in the corresponding index and test a changed operand.

Some printings need only characteristics, properties or shared text templates. An empty body alone does not establish that a card has no effects. `Registered` preserves the presence of a metadata record. `Program` supplies typed hook operations. The [compatibility projection](../compact.rs) preserves old partial summaries and the public `CardIr::is_tier2` bit outside the DSL. Never infer timing or complete semantics from this bit. Runtime handlers are indexed by actual clause occurrence in [the specification](../../spec/clauses.tsv). To trace behavior, follow the family through the compiler into the generated tables and runtime mechanics.

See [compiling cards](../README.md) for snapshot refresh, generation and tests. Historical exports with script data remain supported through `--input`.
