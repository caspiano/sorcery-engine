# Which card rules can share existing operations?

Reviewed 27 December 2026. [Hardcode inventory](hardcode-audit.md) · [Authoring walkthrough](card-dsl-dx.md) · [Authority policy](authorities.md)

**Six rules can lose their name checks now.** They use existing mill, site damage and area damage operations. The compiler now selects them by kind and printed instruction. **Gigantism is the strongest next candidate** for reusing a complete action. Its change affects when the player chooses, so it needs an intentional gameplay migration. Spin Attack and Riptide both have rules issues that a mechanical rewrite would miss.

## How to read the evidence

The [full comparison](kairos-comparison.md) extends the initial publisher sample to every card and printing. It checks the three diagrams and distinguishes current wording from earlier printings.

- **Authority.** Compare the [publisher's card data](https://api.sorcerytcg.com/api/cards) with `cards/catalogue.json` by name, then check the relevant [Codex](https://sorcerytcg.com/codex), [card FAQs](https://sorcerytcg.com/faqs) and [rulebook edition](authorities.md#rulebook-references). The [comparison list](audit/rule-text.tsv) identifies 126 selected cards whose rules strings matched after Unicode NFC and whitespace normalization. This is a text check. It cannot establish diagram geometry, printing faces or legal outcomes.
- **Scope.** All 1,169 publisher names were present locally. Seventeen local records have no exact publisher name. Nine other rules strings differed. Two used different dash glyphs, three need their damage diagrams checked, Druid needs a face check, and Sir Lancelot, Lord of Lies and Mirage need wording review. Hold those nine out of automatic migration. In particular, check exclusion of the source on Lord of Lies and ownership, control and timing on Mirage.
- **Implementation.** Trace the offered action through payment, target checks, later choices, execution, interrupts, final movement of the spell and emitted analysis. An unchanged table proves compatibility with the engine. Publisher conformance requires a separate check.
- **Experiment.** Substitutions below ran in temporary copies. An observed result describes the tested state. A remaining uncertainty stays open even when today's test passes. The canonical declarations retain their current behaviour unless explicitly marked integrated below.

## Integrated without a new executor

| Printed source | Existing operation | What must survive |
| --- | --- | --- |
| Shallow Grave | Genesis → `MillSpellbook(2)` | Top two spells of the controller's spellbook go to the appropriate cemetery in top order. No draw, reveal choice or atlas access. |
| Corruptor Freak, Desecrator Kite, Grief Larvae | Controller's end step → `DamageSite(2 / 1 / 1)` at the source square | Read current site control and Ward. Grief Larvae also works underground. Preserve individual keywords and the distinction between damage and life loss. |
| Infernal Legion | Controller's end step → `Area(3, OtherAdjacentUnits)` | Exclude the source, include other units on its own square, and complete damage choices before the next trigger. |
| Redbreast Robin | Controller's end step → `Area(1, OtherUnitsHere)` | Preserve the source's location including region. Include other friendly units and avatars. Never hit the source. |

The [printed operands](../codegen/effects.rs) now drive both generation and [profiles](../codegen/profiles.rs). Identical instructions with identical operands coalesce. Competing triggers at the same checkpoint require explicit ordering. [The evidence join](../codegen/review.rs) still checks each canonical printing. Removing a name comparison cannot authorize the same hook twice.

The [Damage ruling](https://sorcerytcg.com/codex/d54c08da-2107-484a-9f68-123bb62581b5), [Adjacent definition](https://sorcerytcg.com/codex/1d3363e4-3b12-46fb-99d9-f4319967f484), [Here definition](https://sorcerytcg.com/codex/8e4684e4-479b-45d1-a75b-a41568ea6e6f) and [Interact examples](https://sorcerytcg.com/codex/c60b2516-48e8-4c55-9bc9-9971d98d829e) constrain these operations. In particular, having no recipients differs from attempting damage that gets prevented. Check [top order and draw absence](../tests/site_affinity.rs), [prevention, Ward and end-step suspension](../tests/printed_damage.rs) and [cemetery replacement](../tests/catalog_site_triggers.rs).

**Existing compositions to copy.** Orm Infestor already sequences site damage and healing its controller. A site Ward does not make the heal conditional on damage dealt. Check the [Ward and Death's Door cases](../tests/counterplay.rs). Belfry, Silver Valkyries, Malakhim and Sir Gaheris use the end-step grammar with different scopes. Sugarplum Pixies requires a choice of another nearby ally. Replacing it with a mass untap would change who acts and how many units untap.

## Choosing one ally

[The casting rules](https://sorcerytcg.com/codex/43a73161-4f77-46b1-a23a-f916223a748c?sub=15e240391b4d) expressly use Overpower to illustrate choosing the ally during resolution. [Target](https://sorcerytcg.com/codex/98943611-2a6f-4756-ad9b-a7d6598e9729) requires declaring legal targets and rechecking at resolution. The [Book of Blessings FAQ](https://sorcerytcg.com/faqs) counts targeting a single allied minion as choosing one. A choice does not acquire enemy Ward or visibility restrictions merely because an implementation stores the ID in `target_unit`.

### Gigantism

The following declaration compiled and ran in isolation.

~~~rust
Gigantism {
    spell_plan => SpellPlan::AllyPowerThisTurn { power: 6 };
},
~~~

[Overpower's handler](../src/unit_magic.rs) reads the operand from the resolving card. With an Apprentice Wizard bearing a Book and an allied Bosk Troll, Overpower gave +2 and the replacement Gigantism gave +6. Each issued one Book trace and granted Ward. Both casts carried no unit ID until `ChooseUnit`.

The current Gigantism commits the ally during casting. The replacement moves that choice after reactions. Review cancellation, removal or control change before choice, choosing an avatar, modification immunity, multiple Books, copies, replay input and spell disposal before adopting it. The current prompt has an Overpower-specific name. Reuse a neutral internal name while retaining replay compatibility. Treat the intentional selector and timing changes as visible analysis differences.

### Six boosts share effects, with different restrictions

[The boost executor](../src/catalog/targeted_magic.rs) already performs these operations in order. The table is a proposed decomposition of the payload. Only the Gigantism substitution above was run as a replacement.

| Spell | Resolution choice | Ordered result |
| --- | --- | --- |
| Charge | Any ally | Grant Charge until end of turn |
| Gigantism | Any ally | Add six power until end of turn |
| Invigorate | Any ally | Add three power until end of turn, then the controller heals three |
| Necropotence | Nearby allied Undead | Add three power until end of turn |
| Gift of the Serpent | Allied minion | Grant Lethal until end of turn, then draw a spell |
| Gift of the Wolf | Allied minion | Add two power until end of turn, then draw a spell |

Keep the exact predicates, live modification and avatar protection guards, the spellbook draw, and a single final settlement. A blind conversion to [generic effects](../src/effects.rs) can change refresh timing. The retired summaries omitted both Gift draws and reversed Invigorate's order. The runtime has explicit ordering. A failed grant and an illegal choice require separate tests. No direct publisher answer was found for resolving a Gift with no eligible ally.

Gift of the Frog also draws, but the token needs the chosen minion's square **and** region. Gift of the Raven draws immediately and installs a separate next-strike effect for the turn. Preserve stacking, expiry, the recipient and damage actually dealt under the [Gift of the Raven FAQ](https://sorcerytcg.com/faqs). Neither effect is a numeric boost.

### Book of Blessings counterexample

The [probe matrix](audit/book.tsv) records one cast per spell before retirement of the coarse selector. The [Lash regression](../tests/book_of_blessings.rs) covers the corrected nearby-minion case. In the controlled group the same Apprentice Wizard held the Book and chose the same friendly Bosk Troll. Every `AllyUnit` spell produced one Book cast trace and Ward (10/10). Every `AllyMinion` spell missed both (0/7). Those seven were Fade, Feign Death, the four Gifts and Power of Flight. Gigantism and Gift of the Wolf both granted the correct power while differing on the Book.

The other 36 rows exercise different predicates or actions, including sacrifice and multi-target choices. Treat the trace count as the observation. A Ward may be spent, impossible to grant or supplied by the spell itself. Zero traces in this set do not establish 36 more bugs. A correction must determine whether **one allied minion was actually chosen**, preserve trigger order and carry [eligible Books](../src/catalog/book_of_blessings.rs) from cast to choice. See [existing ordering and copy tests](../tests/book_of_blessings.rs).

## Spin Attack and Leap Attack

A second prototype reused the existing strike sequence.

~~~rust
SpinAttack {
    sequence => steps!({
        let ally = choose(AnyAlly);
        ally.strike_each_here(Enemies);
    });
},
~~~

The [Oversized Units ruling](https://sorcerytcg.com/codex/7f57fe26-eac3-45a4-b449-994fef47d872?sub=3f2914c95836) names both spells. Choose **one occupied location**. The [Strike ruling](https://sorcerytcg.com/codex/8bb6e5a1-6989-4ec1-98d7-ef50283cccf6) and [card FAQs](https://sorcerytcg.com/faqs) distinguish a strike from initiating combat. Keep Stealth and Airborne enemies eligible at that location. Do not open a defend response.

- The current [immediate rule](../src/catalog/immediate_magic.rs) killed enemies on two separate portions of a Mountain Giant at squares 6 and 12 with no location choice. The prototype required a location and hit only the selected portion.
- Four adapted [sequence tests](../tests/catalog_spell_sequences.rs) passed for ordinary strikes, an Immobile ally, oversized location choice and interrupted prevention. Two [Interrogator tests](../tests/catalog_area_effects.rs) passed after the cast and ally choice were separated. They checked the one avatar choice and deferred death scan.
- **Blocked on the Book.** In the controlled case, the existing immediate Spin Attack triggered the Book. The sequence prototype and Leap Attack both produced zero Book traces and no Ward on accepting the ally. Carry the deferred reaction through [the sequence](../src/catalog/spell_sequences.rs), fire it once on the accepted choice, then check prevention, remaining hits, death and final spell destination. Do not merge the prototype until the reaction survives.

## Riptide, Innsmouth Dock and Fire Harpoons!

[The current DSL](../codegen/dsl/cards/magic.rs) already expresses `target(WaterSite).pull_adjacent(AbovegroundUnit).then_draw()`. The compiler shares a spatial relationship with [Innsmouth Dock](../codegen/dsl/cards/site.rs), which uses `Here.lure_adjacent(Minion).once_on_your_turn()`. [The runtime](../src/catalog/zone_choices.rs) still has a specialized water pull.

| Check | Rules and observed result |
| --- | --- |
| Destination | [Riptide](https://sorcerytcg.com/cards/riptide) targets the water site. Check region, water, live identity, enemy site Ward and non-rubble status at the appropriate windows. The adjacent unit is chosen later. |
| Order | Resolve the pull attempt before the draw. With a valid site, the engine requires the unit choice if one is available. With none it still offers the draw. Losing the water site before resolution currently ends both. [The response test](../codegen/analysis/interactions.rs) checks both branches. The two draw interpretations remain open for a direct ruling. |
| Enemy Ward | A Warded enemy unit moved from 6 to 1 and kept its Ward, as expected for a non-targeted mover. With an **enemy Warded Pond** at 1, the engine also offered the pull, moved the unit and left the site's Ward intact. The [Ward rule](https://sorcerytcg.com/codex/ae9b6774-aa8f-45c5-a424-d6d7e58014c3) implies the enemy site's Ward breaks and blocks the pull. Grievous Insult is precedent for an independent draw continuing through Ward. Test that separately from a site becoming invalid. |
| Occupancy | The [Riptide FAQ](https://sorcerytcg.com/faqs) allows choosing a qualifying occupied portion of an oversized unit. A surface Mountain Giant at 6 was omitted against a Pond at 1 by `pullable`'s footprint filter. Choose a qualifying portion, validate the translated footprint, then move the entity once. Voidwalk in the void does not make a unit aboveground. |
| Movement | [Forced Movement](https://sorcerytcg.com/codex/8ffdae56-1aef-44f7-b9af-cdcbc334a377) distinguishes being pulled from taking a step. Riptide offered [Pudge Butcher](https://sorcerytcg.com/cards/pudge_butcher) and excluded [Talamh Dreig](https://sorcerytcg.com/cards/talamh_dreig), as expected. [Innsmouth Dock](https://sorcerytcg.com/cards/innsmouth_dock) moved Immobile Pudge from 3 to 2 and excluded Talamh. Pudge cannot take that step. Force immunity alone does not prevent Talamh taking its own step. |
| Other effects | The [Fire Harpoons! FAQ](https://sorcerytcg.com/faqs) requires the minion as the target. The water site supplies a condition and the caster supplies the destination. No legal minion means no cast just to draw. [Abaddon Succubus](https://sorcerytcg.com/cards/abaddon_succubus) can use a lure check but also requires an arrival. Its heal is independent of damage dealt. A Ward blocking the target cancels the dependent effects. |

Share the location selector, the operation that commits valid movement and a continuation for the draw. Keep “attempted”, “arrived”, “target invalid” and “choice empty” distinct. Repeat the existing [Riptide](../tests/catalog_zone_choices.rs), [step](../tests/forced_movement.rs) and [site](../tests/catalog_site_triggers.rs) cases with Ward, moving sites, non-anchor portions, wrapping, obstacles, interrupted movement and both deck choices.

A counterexample in the opposite direction is [Degradation](https://sorcerytcg.com/cards/degradation). The engine transformed an enemy Apprentice Wizard in a control run. Giving it Ward spent the Ward and prevented the transformation. Its text has no target instruction. Under [Target](https://sorcerytcg.com/codex/98943611-2a6f-4756-ad9b-a7d6598e9729) and [Ward](https://sorcerytcg.com/codex/ae9b6774-aa8f-45c5-a424-d6d7e58014c3), the choice itself should leave Ward intact. Test transformation's own handling of statuses separately.

## Further extractions and where to stop

These are findings from source and ruling review. They require more than replacing a card declaration.

| Group | Reusable part | Required distinction and regression |
| --- | --- | --- |
| King of the Realm and Returned King | Existing selector with tribe filter, power grant to others, then control | Already shared. Keep [layer order](../tests/ongoing_layers.rs) and self-exclusion. Do not use final control as an input to the earlier layer. |
| Avenging Angel, The White Death, Nanurluk | Conditional keyword predicate and live grant | Add the controller's opponent-last-turn death predicate and a multi-keyword grant. Check Charge **and** Lethal separately. [The corrected test](../tests/catalog_minion_conditions.rs) does so. Retain silence, pre-control controller and later Charge loss. Grand Old Boar has a different cemetery condition. |
| Rebecks, The Wild Hunt, Horn of Caerleon | Nearby filters and an ongoing Charge grant | Extend the live grant capability. Preserve self, tribe, side, bearer origin and source suppression. A paid move can finish after leaving range. See [Horn FAQ](https://sorcerytcg.com/faqs) and [tests](../tests/charge_layers.rs). Dwarven Digging Team grants at nearby **sites** and does not grant underground summoning permission. See [Nearby](https://sorcerytcg.com/codex/7de60b0a-855c-4bab-95a7-7e6f172ba4a0) and [summon tests](../tests/summoning_permissions.rs). |
| Boulevard of Bones and Cursed Land | Other site played → spatial filter → apply effect | Skeleton goes on the played surface. Cursed Land causes the played site's controller to lose life. Do not convert that to damage. Rubble creation does not count as playing. Check the specific [FAQs](https://sorcerytcg.com/faqs) and [the existing post-silence loop](../src/sites/rules.rs). |
| Fae City and Cherubim | Aim, trajectory and first collision | Fae City taps an allied Faerie including below the site. The shot starts from the site's surface. Add distinct payer and origin roles before [sharing this projectile](../tests/catalog_site_triggers.rs). |
| Balor and Volcanic Eruption | Direction and region selection | [The FAQ](https://sorcerytcg.com/faqs) requires Balor to affect one unit per other occupied location along the direction, across regions. It is not a series of first-hit projectiles. Eruption needs three distinct directions with separate region decisions. See [flights](../tests/catalog_minion_flights.rs) and [traps](../tests/trap_sites.rs). |
| Mock Court, Court of Equity, Mobbed Court | Rarity-to-amount lookup only | Separate summon cost, casting mana and life loss on cast. Preserve ordering and stacking per source. See [Court FAQs](https://sorcerytcg.com/faqs), [costs](../tests/counterplay.rs) and [Mobbed Court](../tests/mobbed_court.rs). |

## Acceptance for a gameplay change

1. Write the distinguishing case first. Check legal and refused offers, controller, payer, region, when a choice becomes binding, and what opponents can observe.
2. Check invalidation, no candidates, failed and prevented effects, multiple sources and interrupted resolution. Settle the correct final zone exactly once.
3. Compare the generated operations and `--explain` against the real trace. Review intentional differences to offers, timing, analysis, replay, clause sources and application exports. Require a cited ruling and regression for each accepted behaviour change.
4. Start with Gigantism. Establish a shared one-ally resolution choice with Book support before composing other boosts or Spin Attack. Address the movement cases separately. Preserve all working branches while removing each superseded executor.
