# Bugs found while verifying the rules

Each bug has a rule source, the way it was noticed, and what the engine did
before and after. "Before" is commit `b358fe6`, the last one without these fixes. "Now" is the engine with these fixes. Both
columns come from running the same probe on both versions.

Sources: [Codex, Damage](https://sorcerytcg.com/codex/d54c08da-2107-484a-9f68-123bb62581b5),
[Codex, Ordering Ongoing Effects](https://sorcerytcg.com/codex/aa624e74-7c3e-4622-8471-03e05b576c52)
and the FAQs on the [card pages](https://sorcerytcg.com/cards).

## How bugs were noticed

- **Comparison.** A Lean model lists every result the rules allow on a generated
  board. A Rust test plays the board and reports any difference.
- **Reading.** The engine code was read next to the published text. A probe on a
  real board then confirmed the difference.
- **Property tests.** [The rules](../tests/properties/rules.rs) hold for every card and
  name none. `proptest` builds random boards, hands and Avatars from the whole
  catalogue and plays random legal actions. Violations shrink to the fewest cards.
- **Whole boards.** Lean works out control, silence and power on random boards from
  the rules that the card compiler exports.
- **Flagged pair.** `layer-order.txt` lists effects whose inputs change after
  they apply. Each pair was read, then probed.

## Open

The seat-swap property now rotates every occupied portion, carried objects
and Harbinger marks. It compares settled positions only when neither side
consumed randomness. The separate strike comparison excludes Sir Agravaine,
Phantasmal Shade and Candlemas Monks because an attack can involve an extra
striker, kill the striker or end the turn. See [the properties](../tests/properties/main.rs).

### Questions without a published answer

- Bodach Bogeyman carries an enemy that changes sides. The engine drops it, because
  he can only carry enemies. It could also stay and remain disabled.
- Pied Piper takes King of the Realm. The engine moves the King's subjects with him.

## Fixed

### Properties over both seats and every occupied location

- The seat-swap property found that [Maze Minotaur and Trial by Water](../tests/codex_foundations/travel.rs)
  depended on which corner of a Giant was stored first. Each portion now
  obeys the Maze when taking its own step. Trial checks Ward on the chosen
  ally before testing whether the entire body can submerge.
- [Order of the White Wing](../tests/codex_damage/order.rs) could prevent
  entry even after leaving play, miss a copied Giant or reject a free cast
  from hand. The engine now evaluates the live ability over both footprints
  immediately before the group enters. A replaced summon is banished once.
- [Flaming Sword](../tests/codex_damage/credit.rs) could kill a bystander
  without crediting the bearer. The final recipient and actual death now
  determine credit, including when damage is redirected or prevented.
- [Life changes](../tests/codex_damage/life.rs) could restore a previous
  maximum or leave a player above the current one. Tests vary the maximum
  from zero to twenty and check healing, exchange, Avatar replacement and
  recovery from Death's Door. The [authority notes](../spec/authorities.md)
  distinguish the published rulings from the remaining interpretations.

### Choices during triggered damage

Resolving a hit in one call used to skip optional guards and choose the
first mandatory redirect. A strike could even advance to the next step of
a charge before anyone chose prevention. The regression suites for
[replacements](../tests/codex_damage/replacements.rs) and
[interruptions](../tests/codex_damage/interruptions.rs) check both seats,
damage to groups, draws, entry triggers, attacks and ranged shots. A
redirect changes who takes the damage. Independent instructions still
resolve on the original subject.

The low-level synchronous helpers `strike_unit` and `deal_damage_from` have
no input for decisions. Use the action API for player choices.

### Route enumeration and Genesis order

Seven-League Boots could produce over two million complete paths. Arcade of
Bones had the same problem with free steps. The engine now offers a route
to each destination and a bounded set of alternatives. A client can extend
a path one step at a time and submit it whole. Both cards participate in
the randomized properties.

The [entry comparison](../tests/lean/entry_window.rs) now matches all 1,965
orders across 140 groups. Previously, simultaneous Genesis abilities without
a reacting site resolved in a fixed order. The player can now order them,
and a pending artifact choice finishes before the next entrant asks. The
[reproduction](../tests/revelation.rs) uses two Frisky Red Squirrels and
one available artifact.


| Bug | Probe | Before | Now | Noticed by | Basis |
| --- | --- | --- | --- | --- | --- |
| Damage modifiers in a fixed order | My Doomsday Prophet (×2), their Smoldering Hollow (+1), 1 damage | 4 | 3 | Reading | Published: active player's modifiers first |
| Critical Strike ignored in attacks | 6 power attacks | 6 | 12 | Reading | Card text |
| Gift of the Raven ignored in attacks | 6 power attacks at 8 life | 8 life | 14 life | Reading, after Critical Strike | Card text |
| Chain Lightning overcharges | One extra target after Mix Aer | 2 mana | 1 mana | Comparison | Published: increases, then reductions |
| Defending sites skip strike rules | Sir Galahad deals 3 beside Free City at 5 life | 5 life | 8 life | Reading | Published FAQ: "as if it were a 3 power unit" |
| Infiltrate and Puppet Master beat Pied Piper | They take a 1 power minion, then its owner gets Pied Piper | Mine | Theirs | Flagged pair | Published: control in layer 4, Pied Piper after layer 6 |
| Infiltrate and Puppet Master beat King Arthur | The same, with King Arthur | Mine | Theirs | Probe | Card text: "Players can't control cards owned by other players" |
| Betrayal, Love Potion and Seasoned Sellsword lose to an older King of the Realm | They take a Mortal from the King's side | Theirs | Mine | Reading | Published: newest effect in a layer wins |
| Dwarven Digging Team grants to the wrong side | Pied Piper takes a minion beside its old team | No Burrowing | Burrowing | Flagged pair | Published: layer 5 is before Pied Piper |
| Highgate Guide grants to the wrong side | The same, with one damage from a site | Dies | Protected | Flagged pair | The same |
| Bailey blocks its own side | A minion taken by my Pied Piper enters my Bailey | Not allowed | Allowed | Flagged pair | Our reading |
| Subjects do not follow a stolen King | Pied Piper takes a weakened Returned King holding a Skeleton | Skeleton stays behind | Skeleton follows | Flagged pair | Our reading, from the Mesmerism example |

### Found by the property tests and whole boards

| Board | What was wrong | Noticed by |
| --- | --- | --- |
| Lady Iseult with two dying minions, or two dying Iseults | Saved minions left one at a time, so storage order decided who lived. Now everyone is judged first and leaves together. That two Iseults both survive is inferred | Comparison and storage order |
| King of the Realm, Kor Crematory or Granary Rats dying with others | Dead minions left one at a time | Storage order |
| Extra movement near Great Wall, Bailey, Hellmouth and similar cards | A longer move was offered, then refused | Offered actions |
| Holy Water thrown at two minions in one location | Storage order decided which one it hit. Now the player chooses | Storage order |
| Two silencing minions near each other | Storage order decided which one was silenced. Now the older wins | Storage order |
| Flagellant and an Avatar damaged together | The healing could be lost | Storage order |
| Treasures, Flame of the First Ones, Nightmare, Tombstone Wardens, Maelström and group strikes | Storage order decided the sequence | Storage order |
| Azuridge Caravan with Cold Iron Rod, Rest in Peace, Stone-gaze Gorgons and others | A change arrived one settlement late | Settling twice |
| Puppet Master, Frisky Red Squirrel and Sunken Treasure | Nobody could act | Somebody can act |
| Flaming Sword with a strike from an effect | Only attacks splashed. The FAQ says every strike does | Every way of striking |
| Bodach Bogeyman carries a minion that King of the Realm takes | The minion was dropped but stayed disabled | Flagged pair |
| Haast Eagle's rider becomes the stronger one | It was dropped. The Bogeyman FAQ checks power only at the pickup, and the Codex says all carrying works the same way | Reading, by analogy |

Most of these were on the skip lists of the property tests. They were reproduced by
a search that puts the named cards in every game (`WITH="Card A + Card B"`), or by
replaying the board from an earlier failure. Megamoeba's artifacts were found once
the lists were empty.

| Cards | What was wrong | Basis |
| --- | --- | --- |
| Aethermoeba, Megamoeba | Moving while holding something, or while being held, crashed | Published: it "occupied all the locations it was carried through" |
| Megamoeba below and above the ground at once | Picking up an artifact was offered, then refused | Published: it can be in both |
| Jormungand and Sinister Pond, or any transformed oversized minion | The new form kept things it no longer touched | Published: the player who transforms it chooses the location |
| Cage of Sidrak and Infusion Factory | The animated Cage lost its prisoners | Published: the Cage carries them |
| Earthquake and Edge of the World | No legal arrangement existed, so nobody could act | Published: a failed rearrangement changes nothing |
| Goat for Azazel, Sir Gawain | They ignored damage from some effects | Card text |
| Bull Demons of Adum and other cards that strike each unit in a place | Strikes landed one at a time, so Makeshift Barricade saved only the first unit | Our reading: "each" is one moment |
| Vatn Draconis and Tide Naiads | Units submerged one at a time | Storage order must not matter |
| Lacuna Entity and Ultimate Horror | A void with no legal location was offered | Offered actions |
| Bodach Bogeyman and Hillock Basilisk | The Basilisk disabled him during the pickup | Published: a unit is not at rest until its storyline ends |
| The Lady of the Lake | A minion that died as it entered still offered its Genesis choice, then refused it. Now the choice resolves | Offered actions |
| Demonic Contract | A minion could be the caster and the sacrifice | Offered actions |
| Courtesan Thaïs | During the controlled turn, spells with extra costs were checked for the wrong player | Offered actions |
| Vivien the Enchantress and Blasted Oak | A borrowed ability ignored Blasted Oak | Offered actions |
| Evil Twin or Selfsame Simulacrum, and an animated artifact | The copy was refused. Now it enters as the artifact | Our reading, from the published answer about animated auras |

The whole boards also showed that 18 ongoing effects had no declared layer, so the
review of effect order never listed them. The first was the "0 power" of Profane
Revenant and Revered Revenant. The engine was right. The compiler now gives every
such effect a layer.

The random search does not reliably find a bug that needs one exact combination of
cards. It missed the Bogeyman bug when that was put back on purpose. Boards like
that are listed in `mended_boards_stay_mended`, which checks every rule on each.

**Mask of Mayhem** had two faults. It ignored strikes made outside a fight, which
the damage work fixed. The range check also counted the striker. In a fight the
units normally share a location, so that second fault stayed hidden until the
first was fixed. It then doubled strikes against a distant unit. The Codex says
"the strike occurs at the location of the unit being struck". Now only that unit
counts.

The regression tests are in `damage_modification`, `cast_costs`,
`catalog_immediate_magic`, `catalog_equipment_rules`, `site_combat`, `layer_pairs` and
`properties`.

## Not engine bugs

- The Border Militia and Mock Court test expected an old error message.
- Some first comparisons disagreed because of the comparison itself. For example,
  the test Avatar had 20 life, so 24 damage showed as 20.
