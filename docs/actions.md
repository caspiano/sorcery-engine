# Action and operand reference

[Integration guide](integration.md) · [Overview](../README.md)

This reference documents the card-specific `Action` variants, prompt inputs,
and activation operands exposed in `sorcery_engine::actions`
([src/actions/types.rs](../src/actions/types.rs)).

## Labelling shared choices

Match each offered action to the input your player needs to supply.
`Observation::choice_purpose` adds context for the current chooser. It is
optional and can gain new variants. Keep a fallback for the underlying input.

| Input | Example |
| --- | --- |
| `ChooseUnit { unit_id }` | For `OrderPursuit { source_id }`, choose which of several simultaneous arrivals the hunter pursues next. |
| `ChooseEntityAt { entity_id, at }` | `ExtendFootprint` adds a location. `DestroyAt` chooses where an entity is destroyed. |
| `ChoosePlacement { placement }` | The payload specifies a hand or cemetery occurrence, an artifact copy, a footprint or a moving unit. `ReturnFromCemetery { sq }` supplies the fixed square. |
| `ChooseSites { sites }` | `Subset` uses board squares. `Permutation` supplies a destination for each source, ordered by anchor, east, north and northeast. |
| `ChooseCost { choice }` | Match `CostChoice` for life, a hand offering, a random discard or completion of the declaration. |
| `ChooseHandCard { choice }` | `HandChoice` identifies a discard, decline, banishment or form change. Equal cards have distinct hand indices. |
| `ChooseRandomOutcome` and `ChooseRandomDiscardKind` | Render `Observation::random` for the chooser. Match each option by its action to the visible list. |
| `ChooseCaster` and `ChooseCast` | The player can choose a caster before a random spell is revealed. Refresh `pending_random_spell` after the first reply. A copied spell may offer `CastDeclaration::KeepTargets`. |

The player choosing a random outcome may differ from the effect’s controller.
For example, Black Cat can choose a die face on another player’s turn.
`RandomSelection::DieFace` includes the number of sides. Offer only the listed
faces. `OwnSpell` identifies the chooser’s hand slot. `BlindSpell` identifies
an ordinal among eligible spells in another hand. Never resolve a blind
ordinal to a card name or physical hand slot for the chooser. Submit the
matching visible choice index while the request is current.

During a controlled turn, read the resources of `Decision::seat()` through
the authorized viewer's `controlled` observation. Authenticate that viewer
on every submission. A private look can open after a payment. For example,
Clairvoyant first banishes a cemetery occurrence, then shows the acting
seat's top spell in `known_spellbook` before asking `ChooseBottom`.

The [optional tournament opening](integration.md#optional-tournament-rules)
uses the same `ChooseDeck` and `ChooseBottom` replies as Seer. The second
seat chooses before the first turn, independently of who replied to the last
mulligan. A declined look reveals nothing.

For trusted analysis, call `state.choice_purpose(action)` or
`state.pending_choice_source(seat, action)` on the position **before**
applying the action. Source attribution covers selected live prompts,
including declared draws. An unattributed or suspended reply returns
`None`. Use the issued decision to validate a delayed reply.

## Declaring a spell

Use the exact reply supplied by the current decision. The engine can
offer `CastSpell { source: CastSource::Hand(index), .. }` for a spell
whose hand index does not fit a compact cast action. Treat hand indices
as positions in the current hand. Casting, discarding or drawing can
change those positions. Site plays, site copies, and site spellcasters
now accept full-width hand indices.

Teleport uses `TargetSpec::Site`. For `CastMagic`, send the site in
`target_sq` and leave `target_unit` empty. Updated clients should remove
the old `TargetSpec::Teleport` match. The effect offers `Teleport` for a
unit and destination or `TeleportFootprint` for a chosen portion and
rotation. If Ward protects the site or there is no eligible ally, the
spell can finish without a placement prompt.

For simultaneous entries, `OrderPassiveEntry` determines when continuous
effects start. The next decision may offer `OrderGenesis`,
`OrderGrantedGenesis`, `OrderSummonSite` or `OrderSummonAura`. Selecting
one declares an occurrence. Repeated copies of the same ability can
resolve separately even when there is only one distinct menu option.
Targets are chosen before the first trigger resolves.

## Migrating wake choices

Replace reads of `unit.asleep` with `unit.is_asleep()`. Trusted state builders can call `unit.wake()` to clear sleep. Apply the sleep effect through the engine so each application has a fresh identity. The serialized field names remain `asleep` and `sleep_id`.

Match `Action::ChooseWake { unit_id, wake }` in the visible list. The unit
ID identifies the sleeper. Show the player both offered alternatives.
Declining leaves it asleep. Accepting may open a separate spellbook search
for that player. Refresh the decision before showing any search results.

Older builds used deck slots 0 and 1 for this decision. Those replies are
invalid here. Update exhaustive action matches and restore old replays
with their original build. The private snapshot format for pending
start effects also changed.

## Shared actions

The [action vocabulary](../src/actions/types.rs) lives in
`sorcery_engine::actions` alongside legal move generation. The existing
`sorcery_engine::engine` imports remain available.

Match the operation and its source. For example, `Action::PullApart` identifies
a partial row or column by the square where the gap opens and the direction
the occupied run moves. Import `PullApartSource` from `sorcery_engine::engine`.

| Source | What happens at the gap |
| --- | --- |
| `PullApartSource::Avatar` | The acting avatar pays its printed cost. Lavamancer creates Rubble and damages nearby minions. |
| `PullApartSource::Site { hand_idx, copy_from: None }` | The player places the site, for example Rift Valley. |
| `PullApartSource::Site { hand_idx, copy_from: Some(sq) }` | The player places a copy, for example Mirror Realm copying Rift Valley. The source square refers to the board before the shift. |

A missing hand index means the atlas top. Keep blind atlas choices inside
the session. Use `Action::PlaySiteCopy` for copies that do not split a row
or column. This replaces `LavamancerRift`, `PlayRiftValley` and
`PlayMirrorRealm` in Rust and in serialized action records. Keep existing
replays with the engine build that produced them.

## Activations and payments

`Action::ActivateAbility { source_id, ability }` binds the source to the
typed input. A source can be a unit or an artifact. Use `Action::activate`
when constructing an expected action for a trusted test.

| Activation | What the operands mean |
| --- | --- |
| `Aim(direction)` | A direction for the activating unit or its equipment. The source determines range, damage and costs. |
| `Discard { hand_idx }` | Discard the chosen occurrence from the acting seat’s hand. |
| `BanishFromCemetery { owner, index }` | Banish a card from that physical cemetery. Available piles reflect control and protection. |
| `BanishAt { owner, index, at }` | Pay from the indicated physical cemetery and resolve at the chosen square and region. Ward can block the effect after payment. |
| `LaunchAt { helper_id, sq, cost, index }` | The allied helper to tap, the destination and the payment. `LaunchCost::Discard` indexes the acting seat's hand. `Banish { owner }` indexes that cemetery. |
| `SacrificeToSummon { from, index }` | The acting seat’s hand or the pile returned by `effective_cemetery_owner(seat)`. The source unit pays the sacrifice. |
| `FreeCaptive { unit_id, restraint }` | Release only the selected restraint on this captive. |
| `Push { pusher_id, direction }` | The artifact supplies the movement rule and the pusher pays the tap cost. |
| `WithUnit { unit_id, target_id }` | Choose the unit to tap and the entity it acts on. Siege Ballista and Battering Ram use this in place of a printed slot. |
| `UnitAt { unit_id, at }` | Choose a specific occupied portion of a unit. Preserve the full location, including region. |
| `Printed { slot, target_sq, target_unit }` | A source's printed ability and its optional square and entity targets. Keep the slot opaque. |

If you implement `ScriptRegistry::unit_ability`, wrap existing target-based
callbacks in `UnitAbility::Targeted`. Use `UnitAbility::Explicit` to enumerate
typed activations and receive the selected input in the resolver. The
engine checks the same offers before applying the input. Forward
`UnitAbility::Catalog` unchanged when wrapping the built-in registry.
Its rule carries both the offer and the resolution operands, including
the continuation for a pending damage decision. The registry
controls the once-per-turn limit. A delegating registry should also
forward `native_deathrite` and `native_end_of_turn` so choices, movement
and damage prevention resume with the active registry and trace. The
corresponding synchronous hooks remain available to direct callers.
Keep private details out of player-facing operands.

When several abilities trigger at the end of a turn, submit an offered
`OrderEndTrigger` and refresh the decision. An ability may ask for a
`ChooseUnit`, a `ChooseEntity`, or a `ChooseStep`. A missing step destination
declines the move. For `ChooseOptional` with `OptionalEffect::Trigger`,
`source_id` identifies the unit and `accept` applies or declines the whole
effect. A later trigger can disappear if its source leaves the realm.

For explicit spells, `Action::cast` takes a `CastSource`, caster, optional
origin and target. `BanishForCopy { owner, index }` banishes the physical
card before casting a temporary copy. For placement at a granting
artifact, use `SpellbookTop(TopCast::AtArtifact { artifact_id })`.
`Action::discard(index)` constructs a hand discard in a pending prompt.

For prevention, `PreventionKind::Printed` spends the unit's own pool.
`PreventionKind::Bearer` spends the pool granted by carried equipment.
`DamagePrevention::ReturnArtifact` identifies the specific equipment.
`DamageRedirect::Granted` carries the recipient and the granting caster.
Refresh the decision after each payment.

Before prevention, each player applies their own damage modifiers, starting
with the active player. If the order changes the result, the engine offers
`ChooseDamageModifier { unit_id, modifier }` for each of them. The chosen
modifier applies to that unit's hit first. The same decision can offer
`ChooseDamageRedirect`, because a redirection can also change which modifiers
apply. `observation.damage_redirect` shows the chooser, the recipient and the
current amount. Some triggered damage resolves without a decision. It uses the
order that deals the most to an enemy or the least to an ally.

When an attacker splits a strike, declare the shares first. If placing a
Lance bonus on different fighters can change the outcome, the engine offers
`ChooseDamageModifier` with that Lance’s artifact ID and a recipient’s
`unit_id`. Pick one recipient for each such bonus. The normal modifier
choices follow for each hit. A Lance can never increase the site’s share.

For site abilities, match `Action::ActivateSite { sq, target }`. Look up
the effective site at `sq`, including any copied form. A `SiteTarget::Site`
names another site, `Destination` selects a flight destination and
`Offering` identifies a minion to sacrifice. The source site determines
the effect. Floodplain floods the target and Sinkhole sacrifices itself
to destroy the target. Cloud City uses a destination and Elder Ruins uses
an offering.

Use `ChooseDirection` and `ChooseProjectileHit` for volleys,
including Firebolts. Each projectile can ask for a fresh target. Read the
next offer after every choice, including after prevention and deathrites.

Combat spells use `CastResponse { source, caster_id, target }`. The
`ResponseTarget` is either `AttackedAlly` before defence or
`Defender(unit_id)` afterwards. For trusted analysis, call
`engine::offered_spell(state, seat, action)` on a current offer to identify
its spell, including a private, stolen or spellbook response. A stolen
response stays in the viewer's stolen choices. Resolve movement with
`Evade { dest }` and use `None` to decline. The current battle supplies the
legal destinations and determines how the unit moves.
