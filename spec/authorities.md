# Official rules and engine interpretations

Use the [rulebook references](#rulebook-references) for the scope of each
publisher rule. When two publisher sources differ, consult the
[recorded exceptions](#differences-between-publisher-sources).

The engine also needs decisions for cases the sources leave implicit.
For example, the [King](#king-of-the-realm-and-changes-of-control) and
[Bodach](#bodach-bogeyman-and-changes-of-control) sections describe the
behaviour we enforce in tests. [Cases requiring separate review](#interpretations-requiring-separate-review)
identify where a more specific ruling or interface decision could affect
the implementation.

## How we review a ruling

Start with the publisher’s [rulebook](https://sorcerytcg.com/get-started/player),
[card library and FAQs](https://sorcerytcg.com/cards) and
[Codex](https://sorcerytcg.com/codex). Check the printing and applicable errata.
When sources differ, precedence is **Erik’s Curiosa > Kairos Archive > Kurio**.

- [Kairos Archive](https://kairosarchive.net/) supplies printing identities,
  card history and errata links for catalogue review. The companion builder
  uses [registry v3.6.2](https://github.com/sadkinglabs/sorcery-registry/tree/v3.6.2).
  A difference in card text prompts review before gameplay changes.
- [Kurio](https://kurio.cards/) indexes FAQ, Codex and rulebook passages by
  card. We use its archive to locate related rulings and cross-check readings.

When an archive differs from a clear publisher ruling, follow the publisher
and record the discrepancy. If official sources conflict or leave a question
open, flag the interpretation for review. For a resolved case, record the
primary source, pinpoint, review date and regression scenario in the
[ruling register](rulings.json).

## Rulebook references

**RB26.10** denotes Erik’s Curiosa, [October 2026 standard rulebook](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view),
linked in the [12 October release notice](https://sorcerytcg.com/news/sorcery-contested-realm-october-2026-rules-update).
Rechecked 30 December 2026. Printed pages match PDF pages in this edition.
SHA-256 of the reviewed PDF is `eb5e1eb2eafa81a5f61754d6cb0739d9b18906481caf9c2c1ea097944352f316`.

The identifiers below are local cross-references. Each pinpoint supports only
the stated proposition. The summaries are our readings. All storage layouts,
algorithms, prompts, proofs and test fixtures are engineering decisions.
An uncited card interaction remains an interpretation pending review.

| ID | Official pinpoint | Scope of reliance |
| --- | --- | --- |
| <a id="token"></a>TOKEN | [RB26.10, p. 7](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=7), Token Minions | Tokens cannot belong to a deck. When a token would enter any zone outside the realm, remove it from the game instead. |
| <a id="set"></a>SET | [RB26.10, p. 11](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=11), Setup, step 5 | Each seat gets one mulligan. Prompt sequencing is an implementation choice. |
| <a id="end"></a>END | [RB26.10, p. 11](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=11), Winning the Game | Check the terminal condition before continuing a suspended action. |
| <a id="map"></a>MAP | [RB26.10, p. 12](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=12), Navigating the Realm, pp. 12–15 | Distinguish square, region and location when selecting targets. |
| <a id="zone"></a>ZONE | [RB26.10, p. 10](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=10), Game Zones | Keep each pile distinct. Serialization and entity IDs are internal. |
| <a id="turn"></a>TURN | [RB26.10, p. 16](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=16), Turn Summary | Use the turn phases to distinguish turn events from action events. |
| <a id="open"></a>OPEN | [RB26.10, p. 16](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=16), Your First Turn, No Card Draw and Establishing Your Domain | The starting player skips Start step 4. Each Avatar must establish its first site on its own square during its first Main Phase. |
| <a id="pay"></a>PAY | [RB26.10, p. 17](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=17), Available Mana and Spent Mana, then p. 18 Elemental Threshold | Evaluate current sources and spending separately from threshold. |
| <a id="cast"></a>CAST | [RB26.10, p. 19](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=19), Casting Minions through Casting Magics | Apply the placement rule for the spell type. Check Summon separately on p. 36. |
| <a id="act"></a>ACT | [RB26.10, p. 20](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=20), Activating Abilities | Check activation conditions and costs before granting the effect. |
| <a id="move"></a>MOVE | [RB26.10, p. 21](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=21), Move and Attack | Separate the movement from the attack opportunity. |
| <a id="hit"></a>HIT | [RB26.10, p. 22](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=22), Attacking the Enemy and p. 23 Damage to Minions | Check the attack target and account for damage to the affected unit. |
| <a id="def"></a>DEF | [RB26.10, p. 24](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=24), Defend and p. 25 Intercept | Evaluate these responses at their distinct timing windows. |
| <a id="travel"></a>TRAVEL | [RB26.10, p. 28](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=28), Teleporting, When Sites Move and Carrying Units | Distinguish a step from teleportation and movement of the underlying site. |
| <a id="trap"></a>TRAP | [RB26.10, p. 29](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=29), Traps and p. 36 Trap (X) | Check the trap condition and its timing separately from ordinary activation. |
| <a id="own"></a>OWN | [RB26.10, p. 30](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=30), Ownership and Control | Track ownership independently of current control. |
| <a id="shot"></a>SHOT | [RB26.10, p. 30](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=30), Projectiles and p. 34 Projectile | Use the path and first impact. Let the firing player break eligible target ties. |
| <a id="static"></a>STATIC | [RB26.10, p. 30](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=30), Static/Ongoing Effects | Apply ongoing effects during resolution, ahead of triggers. No numbered layer sequence is given here. |
| <a id="queue"></a>QUEUE | [RB26.10, p. 31](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=31), The Storyline, Triggered Abilities, paragraph beginning “If multiple events” | At a shared point the non-active seat places events first, then the active seat. Each orders its own events. |
| <a id="death"></a>DEATH | [RB26.10, p. 33](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=33), Deathrite and Dies, Destroyed, & Killed | Distinguish the death event from resolution of its triggered effects. |
| <a id="form"></a>FORM | [RB26.10, p. 36](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=36), Transform | The transformed minion retains its controller. |

## Differences between publisher sources

The Codex snapshot records three places where the engine follows another
publisher ruling. The [review](codex-review.tsv) identifies each affected
block and links the decision to a passing example in [the register](rulings.json).

- **Simultaneous triggers.** The publisher last updated the
  [Storyline entry](https://sorcerytcg.com/codex/081fc13c-49fb-4893-90c1-1ba5324e6241?sub=b05a5698a7f3)
  on 26 May 2026. It gives the active player first declaration. The later
  [October rulebook, p. 31](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=31)
  and its [summary on p. 37](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=37)
  give the non-active player first declaration and first resolution.
  Each player sets the order of their own triggers. The engine follows
  the October rule. The draw test swaps the active seat and artifact
  storage order, then checks both decisions and the complete effect trace.
- **Druid.** The [example of splitting an event](https://sorcerytcg.com/codex/081fc13c-49fb-4893-90c1-1ba5324e6241?sub=1c214da0a0a8)
  quotes an older version of Druid. The [updated card text](https://sorcerytcg.com/cards/druid)
  summons Tawny at the Druid on its controller's first turn, even when
  drawing a site. The three repetitions of the old condition follow this
  correction. The example still illustrates how site Genesis interrupts
  the ability before the summon.
- **King Arthur.** The general [ownership entry](https://sorcerytcg.com/codex/40fc4dfb-0290-4f9e-9f98-4ad5b28ccc8f)
  excludes carriable artifacts from Arthur's rule. The [card FAQ](https://sorcerytcg.com/cards/king_arthur)
  addresses a stolen Ring of Morrigan directly. The owner controls the
  carried Ring while the bearer still gets its ability. The engine follows
  this more specific ruling. Both entries were updated on 19 May 2026.

**Tokens.** [Banished](https://sorcerytcg.com/codex/703eaeda-d0ac-46ca-9103-a2f9fadf327a)
and [RB26.10 p. 12](https://drive.google.com/file/d/1sgQo0xf0N2teIR0zlyl91g9j6LVncZnr/view#page=12)
use banishment for removal from the game. Under [TOKEN](#token), printed
tokens and summoned copies disappear on exit. They create no additional
physical card to review. A physical card that changes form retains its
identity for the relevant destination.

## Opening decisions

The [ordinary opening fixture](../tests/transition_invariants.rs) compares
`ordinary_start_matches_lean_in_both_seats` against [Start](../verification/Sorcery/Start.lean).
The engine represents the opening home-site prompt inside Start. Later turns
require an explicit pile choice before ordinary main actions. Rejected
actions must preserve the phase and both piles. These are interface decisions.
The model ends after that choice and does not establish compliance with
every subsequent first-site restriction. The empty-site synthetic fixture
allows play to continue without adding an extra draw.

The optional [tournament opening](https://sorcerytcg.com/codex/c50ff53f-9b65-4695-8cf5-082a2a890106)
runs after both mulligans and before the first turn. It is independent of the
[simultaneous death blow option](https://sorcerytcg.com/codex/2cffd099-b5f5-4af6-9ce9-966ac6d1306c).
The [event tests](../tests/codex_story/tournament.rs) cover both settings
and recovery during the private choice. Standard games use neither option.

## Interpretations requiring separate review

Each case below gives the engine's current answer and the supporting
evidence. The cited sources leave part of the interaction or the choice
of prompts open.

- **Life at a reduced maximum.** [Deathwish](https://sorcerytcg.com/cards/deathwish)
  rounds down and immediately caps the current total. A maximum of one
  can therefore become zero. [Divine Intervention](https://sorcerytcg.com/cards/divine_intervention)
  removes Death's Door and sets life to one. If the maximum is still zero,
  we apply the [Life rule](https://sorcerytcg.com/codex/f8cfde2b-b0e8-4052-a48d-6010454e3a7d)
  again, leaving the player at zero and back on Death's Door.
  [Kairos](https://sorcerytcg.com/cards/kairos_the_archivist) preserves player
  life totals. We include the maximum in those totals, as
  [Mephistopheles](https://sorcerytcg.com/cards/mephistopheles) does when
  changing Avatars. The [life tests](../tests/codex_damage/life.rs)
  exercise both seats.

- **Sacrifices during a spell.** We read the instructions on
  [Ash of Effort](https://sorcerytcg.com/cards/ash_of_effort) and
  [Bone Spear](https://sorcerytcg.com/cards/bone_spear) as effects. Neither
  names an additional casting cost. Under
  [Casting Magics](https://sorcerytcg.com/codex/43a73161-4f77-46b1-a23a-f916223a748c?sub=15e240391b4d)
  the caster chooses the sacrifice at resolution. The
  [cast reaction tests](../tests/codex_foundations/nontargeted.rs)
  change the available subjects before the choice.

- **Loot Goblin.** We treat the five steps as one path under
  [Movement on the Storyline](https://sorcerytcg.com/codex/081fc13c-49fb-4893-90c1-1ba5324e6241?sub=5cc43d73ec66).
  The opponent declares the route before the first departure. Reversing a
  step is allowed, repeating a directed step is forbidden, and a dead end
  commits the available prefix. Only actual departures leave Treasure.
  The [storyline tests](../tests/codex_story/story.rs) cover both answers
  to Troll Bridge and an immediate death at Bottomless Pit.

- **Choosing a step toward water.** For [Maelström](https://sorcerytcg.com/cards/maelstrom)
  we use the controller tie-break in the [Lure FAQ](https://sorcerytcg.com/cards/lure)
  and [movement rule](https://sorcerytcg.com/codex/248f42b3-ce6e-422d-9c27-c3072f192811?sub=facd143fe69d).
  Connected water determines which portions can be pulled. From a diagonal,
  Maelström's controller can choose either legal orthogonal step that brings
  the selected portion closer. A surface step may end on land. Underwater
  movement needs water. The [pull tests](../tests/maelstrom.rs) include a
  position with just one legal step and try every pair of squares.
  For [Call of the Sea](https://sorcerytcg.com/cards/call_of_the_sea)
  we treat a body already occupying the destination as unable to step closer.
  The caster chooses between tied routes before anyone moves.
  The [connection tests](../tests/codex_movement/connections.rs) compare
  an irregular body with two possible steps and a Giant on mixed terrain.

- **Free City**. The [card FAQ](https://sorcerytcg.com/cards/free_city)
  lets the site strike with 3 power and keeps its site type. The
  [Ally entry](https://sorcerytcg.com/codex/040cd91a-60f2-4a12-bebc-b9bf482b9877)
  requires a unit unless another type is named. We therefore apply Mask of
  Mayhem to a strike against a nearby unit. Golden Harp requires a unit
  dealing the damage, and Critical Strike waits for an ally to strike.
  The FAQ leaves these modifier combinations implicit. See the
  [site combat](../tests/site_combat.rs) and [damage](../tests/codex_damage/damage.rs)
  checks.

- **QUEUE**. [Storyline order](../src/turn/order.rs) applies to competing
  Deathrites, draw triggers, end triggers, simultaneous Genesis, cast
  reactions and wall crossings. See [draw_resolution](../tests/draw_resolution.rs)
  and [death_order](../tests/death_order.rs). Both declarations finish before
  effects fire. The Ghost Ship and Giant Shark example on p. 31 supports
  non-active resolution first. The rule does not specify which internal
  prompts a client should expose, nor a priority order for unrelated
  suspended frames. Those remain separate review items.

- **Scatter after the bearer has moved.** [Scatter](https://sorcerytcg.com/cards/scatter)
  gives each carried artifact [its own push](#forced-movement-and-simultaneous-pushes).
  If the bearer is pushed first, the artifact goes along and then still gets
  that push, because the participants are fixed before the first one. No
  publisher text covers this order. See `scatter_pushes_an_artifact_after_its_bearer`
  in the [ruling tests](../tests/card_faqs/chat_rulings.rs).

- **The Rack under Sphere of Animosity.** The FAQ of [The Rack](https://sorcerytcg.com/cards/the_rack),
  last edited on 19 May 2026, says that the Avatar must be able to enter the
  location. The FAQ of the [Sphere](https://sorcerytcg.com/cards/sphere_of_animosity)
  says that an Avatar under it can't enter locations outside it. We combine
  them, so The Rack offers only locations that the Sphere occupies. Neither
  FAQ names the other card. See `the_rack_cannot_stretch_an_avatar_out_of_the_sphere`
  in the [ruling tests](../tests/card_faqs/chat_rulings.rs).

- **Fights for a spell by a disabled ally.** A [disabled](https://sorcerytcg.com/codex/08fff20b-76c1-45c3-b13f-989202cdacf0)
  minion can't take an action granted by another card, such as Raze. We read
  the fights of [Duel](https://sorcerytcg.com/cards/duel) and
  [Blaze of Glory](https://sorcerytcg.com/cards/blaze_of_glory) as such actions.
  A disabled minion can still be in a fight when it is attacked, so a judge
  may decide otherwise. See `a_disabled_ally_cannot_fight_for_a_spell` in the
  [ruling tests](../tests/card_faqs/chat_rulings.rs).

## <a id="layers"></a>LAYERS · Conditional effects and timestamps

Erik’s Curiosa, [The Codex, Ordering Ongoing Effects – The Layer System](https://sorcerytcg.com/codex/aa624e74-7c3e-4622-8471-03e05b576c52),
reviewed 20 December 2026. This supplements STATIC and OWN. The numbered
layers below come from the Codex. Regression names refer to
[ongoing_layers](../tests/ongoing_layers.rs).

- **Adding and Removing Abilities Out of Order**, conditional effects,
  first two examples. Check Piper after layer 6. Sword and Shield leaves
  Foot Soldier at power 3 with its original controller. Bannerman’s bonus
  has already been evaluated when Piper takes the opposing Skeleton, so
  it stays at power 1. See `piper_checks_power_once_after_equipment_and_bannerman`.
  The [Lean model](../verification/Sorcery/PowerControl.lean) contrasts
  this order with reading the final controller. The [compiled grant check](../codegen/analysis/interactions/power_control.rs)
  and `power_control_matches_lean_before_and_after_bonus_removal` share the
  [expected results](../verification/fixtures/power-control.txt).
- **Same section**, third example. Check Bound Spirit after layer 5 grants
  Spellcaster. Eerie Coral can enable the Spirit through an adjacent Bosk
  Troll or on the Spirit itself. See `coral_enables_bound_spirit_and_only_grants_water_casts`.
- **Timestamp Order**, opening paragraph and bullets 1–3. Apply older
  effects first, subject to dependencies. Passive effects date from entry.
  Triggered and activated effects date from their trigger or activation.
  For simultaneous passive entries, the active seat orders its cards first.
  See `boneyard_orders_passive_kings_active_first_even_though_genesis_is_reversed`.
  This ordering is separate from QUEUE.

**Derived case.** For independent eligible Pipers with unchanged controllers,
the last applied grant determines control. The Codex illustrates simultaneous
entry with Kings. Applying that ordering to Pipers is a deduction tested by
`boneyard_pipers_apply_active_first_after_power_in_both_seats` and, for
sequential entry, `power_control_matches_lean_for_every_source_removal_order`.
These tests do not establish ordering for mutually dependent grants or the
choice among several simultaneous entries by one seat.

## King of the Realm and changes of control

The King's current controller gains control of the Mortals affected by his
ability. Changing control of the King preserves the ability's timestamp,
so a newer control effect can still take precedence for an individual Mortal.

We apply the Codex's Mesmerism example to Pied Piper of Hameln as well.
The Piper is a Mortal, so the King normally controls him. If an opponent
takes the Piper with Mesmerism and the King's power falls to one, the
opponent gains the King and his subjects. The [control regression](../tests/layer_pairs.rs)
also checks that removing the Piper reverses the transfer.

## Bodach Bogeyman and changes of control

The engine treats enemy status as a condition for continued carrying.
When a captive becomes an ally, Bodach Bogeyman drops it immediately
and his disabling effect ends. The [control regression](../tests/layer_pairs.rs)
checks King of the Realm, Pied Piper, Mesmerism and Betrayal.

## Casting and carrying Jormungand

*Jormungand* is cast to an outer site that the player controls or may cast
him to. He stays at that site and occupies all outer locations from there.

He can't be moved, so no unit can carry him. "Can't be modified" doesn't
prevent carrying: *Monks of Kobalsa* can be carried. The Codex entry
Carrying Units doesn't cover this, so it is our reading.

A minion that becomes *Jormungand* keeps its own squares and also occupies
all outer locations. It doesn't move, and can be fought at its own squares.
This is a community reading without a published source. The Codex entry
Transform calls the new form the same game object, and the card doesn't say
that he occupies only the outer locations. Only those are safe, so he leaves
the realm if one of his inner squares becomes a void.

## Entering beside a silencer

*Shackled Demon* isn't disabled if a minion that enters with him silences
him. The Codex entry Ordering Ongoing Effects applies an effect that removes
an ability before that ability. Age matters only if two effects would remove
each other. See `a_shackled_demon_dealt_beside_the_sisters_is_not_disabled`.

## East and West on a Treasure Map

The Codex entry East and West uses the first player's point of view. Both
players' maps are read from that seat. See
`both_players_read_their_maps_from_the_first_players_seat`.

## Picking up, stealing and snatching

*13 Treasures of Britain* act when picked up. *Telekinesis* "snatches and
picks up", so a snatch alone isn't a pickup. *Sneak Thief* and *Lord of
Greed* don't set the Treasures off. This is our reading of the card texts.
See `only_a_theft_that_picks_up_the_treasures_sets_them_off`.

## Entry interrupts a summoning ability

[The Lady of the Lake](https://sorcerytcg.com/cards/the_lady_of_the_lake)
(Arthurian Legends, Genesis, reviewed 26 December 2026) makes the shuffle
conditional on summoning the selected card. The [Summon entry](https://sorcerytcg.com/codex/679db7d7-3cb3-4655-b84b-53c4bd6ed637)
defines a summon by entry and explicitly covers an unpaid Mock Court cost.
In that case the summon fails and the Lady stays where she is.
See `unpaid_cemetery_summon_leaves_the_source_in_play`.

The [Deathspeaker FAQ](https://sorcerytcg.com/faqs) on Genesis before
banishment explains how entry interrupts another ability. Applying that
general timing rule here, a summoned minion finishes its Genesis before
the shuffle. If Cauldron Crones sacrifices the Lady in the meantime, her
new cemetery occurrence stays there. See
`cemetery_summon_runs_genesis_before_returning_the_same_source`. This
application is derived from the general rule.

## Abilities of Avatars on another unit

Reviewed 2 January 2027. Vivien the Enchantress "has the other printed
abilities of all Avatars and Spellcasters in the realm". The Codex settles how
to read them. Under Abilities that Reference the Card's Own Name, a name in the
text becomes the name of the unit that has the ability. Under "You", the word
means the player, or their Avatar where "player" makes no sense. We apply both
to every unit with a borrowed ability.

| Ability | Reading on Vivien |
| --- | --- |
| Witch, Persecutor, Pathfinder, Archimago, Lavamancer, Realm-Eater, Bladedancer | Vivien acts, and pays any tap herself. Distances count from her. |
| Geomancer | Vivien replaces a Rubble adjacent to herself. Rubble for an earth site goes "adjacent to you", next to her controller's Avatar. |
| Avatar of Water, Waveshaper | Vivien taps. "Your body of water" is the one that her controller's Avatar occupies (FAQ), and the Avatar teleports. |
| Avatar of Air | Her controller's Avatar has to occupy the air site. |
| Imposter | "Mask yourself" puts the mask on her controller's Avatar. |
| Dragonlord | Nothing. The Dragon is set aside before setup, and the Imposter FAQ gives a later Dragonlord none. |

The readings for Imposter and Avatar of Air are interpretations. No FAQ
covers them. Avatar of Earth ("You have +1 power for each nearby earth site")
is open: the engine still gives the power to Vivien, not to the Avatar.

An ability that says "once on your turn" has one use for each unit and each
card that gives it. See `tests/borrowed_actions.rs`.

## Citation policy

For each new rule claim record the edition, printed page, heading and
paragraph or step, the proposition, exceptions and a named regression test.
For a card add its printing or erratum, official card URL, FAQ question
and review date. Prefer the publisher’s specific applicable ruling. If
sources conflict, preserve both pinpoints and mark the issue unresolved.
[Compendium community rulings](https://compendium.sadkinglabs.com/explore/rulings)
supply interaction questions. Reproduce the position and check the publisher’s
rules before recording an answer. For example, see `forced_surface_entry` and
`pull_apart_occupants` in the [decision register](rulings.json).
When an edition changes, retain the old identifier and review affected
claims before switching them to the new authority.

## Forced movement and simultaneous pushes

Reviewed 20 December 2026. The [decision register](rulings.json) links each
interpretation to the exact regression and affected clause.

- [Storyline, Simultaneous Effects](https://sorcerytcg.com/codex/081fc13c-49fb-4893-90c1-1ba5324e6241?sub=48346f868e2a),
  paragraphs 1–2, and [Windblast](https://sorcerytcg.com/cards/windblast)
  (Beta), FAQs on timing and carried artifacts. The whole push commits
  together. Resolve its consequences afterwards. [Scatter](https://sorcerytcg.com/cards/scatter)
  (Gothic) specifies individual pushes. Freeze the original participants,
  then compute legal steps after the preceding push and its children finish.
  The frozen participant list is an engine interpretation. The
  [sequence regressions](../tests/catalog_spell_sequences.rs) distinguish
  `scatter_excludes_a_skeleton_created_by_an_earlier_push_until_the_next_cast`
  from `scatter_recomputes_the_remaining_steps_after_the_border_moves`.
- Windblast FAQ on carried artifacts, with
  [Carrying Artifacts](https://sorcerytcg.com/codex/0071b464-5f55-4aaa-b959-f51ae80f902c).
  A push moves carried artifacts too. Windblast leaves them with their
  bearers only because all of its pushes are simultaneous. Scatter pushes
  one thing at a time, so each carried artifact gets its own push. One that
  then shares no location with its bearer is dropped, even if it "can't
  drop". See `scatter_pushes_a_carried_artifact_away_from_its_bearer`.
- [Forced Movement](https://sorcerytcg.com/codex/8ffdae56-1aef-44f7-b9af-cdcbc334a377),
  final paragraph, and Scatter FAQs on oversized units and changing regions.
  Apply the regional limit to each portion. A Giant's Voidwalk can permit
  its own movement when the same translation by Windblast would fail.
  See `giant_cargo_changes_region_with_its_portion`.
- [Oversized Units](https://sorcerytcg.com/codex/7f57fe26-eac3-45a4-b449-994fef47d872),
  Determining Size and Occupying Locations and Moving, with
  [Mudslide](https://sorcerytcg.com/cards/mudslide) (Gothic), both FAQs.
  Test every occupied portion for column membership, then move the unit once
  in the common direction. This is a deduction from the two sources.
- [Aura, Moving Auras](https://sorcerytcg.com/codex/1c5c02a4-586e-4bfd-99ce-11e9230ed140?sub=cfade9791284),
  paragraphs 1–3. An unanimated aura may span the void and surface while
  moving. Applying Scatter to such an aura follows from its scope and the
  FAQ excluding the site. Recompute the border along with its area.
