# Integrating the Sorcery engine

[Overview](../README.md) · [Deck registration](#deck-registration) · [Hosting](#hosting-a-match) · [Local play](#trusted-play) · [Simulation](#policy-simulations) · [Replay](#recovery-and-diagnostics) · [Card rules](#named-card-targets)

The central unit of interaction is a **decision**. A turn can contain many
decisions, and the player responding to an effect may be different from the
player whose turn it is. Let the engine tell you who can act after each reply.
A UI that simply alternates seats will lose responses during opening and
interruptions.

Use `sorcery_engine::session` for the common types and constructors. The
[crate root](../src/lib.rs) lists the specialized modules. Build the full
reference with `cargo doc --locked --all-features --no-deps --open`.
The default features cover registration, play, simulations and hook traces.
For serialized decisions, recovery logs and snapshots, enable `ecs-replay`
in the application manifest.

```toml
[dependencies]
sorcery-engine = { git = "https://github.com/caspiano/sorcery-engine.git", features = ["ecs-replay"] }
```

Commit your application’s `Cargo.lock` to keep builds on the same engine
revision. To pin a specific commit in the manifest, add `rev` to the dependency
with the full Git commit hash.

## Deck registration

Resolve external names with `card_by_name`. Return unrecognized names to the
importer for correction. Keep the original names and quantities if users need
to edit or migrate a deck. Numeric catalogue IDs are local to a build.

For example, a builder can validate a complete Constructed list in two rows.
The two exceptions here are independent. Magician removes the Atlas and
Grey Wolves removes its own Spellbook copy cap. Replacing Magician with
Sorcerer leaves the Wolves legal but creates an Atlas shortfall.

```rust
use sorcery_engine::session::*;

let mut rows = [
    DeckEntry { zone: DeckZone::Avatar, card: card_by_name("Magician").unwrap(), quantity: 1 },
    DeckEntry { zone: DeckZone::Spellbook, card: card_by_name("Grey Wolves").unwrap(), quantity: 60 },
];
assert_eq!(validate_entries(GameFormat::Constructed, &rows), Ok(()));
rows[0].card = card_by_name("Sorcerer").unwrap();
assert_eq!(validate_entries(GameFormat::Constructed, &rows),
           Err(vec![DeckViolation::TooFew(DeckZone::Atlas, 0, 30)]));
```

`validate_entries` combines repeated rows for copy checks. Each quantity must
be positive. Keep unresolved imports and the maybeboard outside these four
zones. The Collection is a registered pile. Resolve pre-game choices in the
name, for example `Treasure Map [X=A1]`. Seeker counts different valid marks
separately. An unmarked Map still needs a choice.

| Format | Minimum Spellbook | Minimum Atlas | Collection and ordinary rarity policy |
| --- | ---: | ---: | --- |
| Constructed | 60 | 30 | Up to 10 Collection cards. Count them toward copy caps. |
| Casual | 60 | 30 | No size cap. Ordinary rarity caps count the main piles. |
| Limited | 24 | 12 | No size cap or ordinary rarity caps. |

Avatar restrictions still apply. Magician requires an empty Atlas and allows
sites in the Spellbook. Pathfinder restricts duplicate Atlas sites. Duplicator
requires pairs of Uniques in the main piles. Grey Wolves and Relentless Crowd
are exempt only in the Spellbook. See [DeckRules](../src/deck.rs) for
incremental edit checks. An editor can allow a single Unique while the user
adds its partner, then require the pair at registration. Event bans and
ownership of a Limited pool require information supplied by the organizer.

### Comparing and exporting lists

Use `DeckSpec::registration_key()` to deduplicate lists or detect mirror matches
within a catalogue build. It ignores order within each pile and preserves the
avatar, quantities, Collection and pre-game marks. Generate a fresh key after
edits. Keep the original deck order for shuffling and replay.

`CardId` equality groups copies by definition. Compare `card.registered()`
when marks matter. Displaying this value on a validated card produces a name
such as `Treasure Map [X=A1]` that `card_by_name` can read back. Runtime copy
serials stay out of exported lists.

### From list to match

`DeckSpec` holds an avatar and three ordered vectors with one entry per copy.
Use `deck.validate(format)` for a single expanded list. Handle the returned
`Vec<DeckViolation>` by variant for UI messages or localization. Retain
the order of copies when reproducing a deal.

```rust
use sorcery_engine::session::*;

fn opening() -> Result<Session, SetupError> {
    let deck = DeckSpec {
        avatar: card_by_name("Magician").unwrap(),
        spellbook: vec![card_by_name("Grey Wolves").unwrap(); 60],
        atlas: vec![],
        collection: vec![],
    };
    Session::new(GameConfig {
        references: [None; 2],
        decks: [deck.clone(), deck],
        first_player: 0,
        seed: 17,
        format: GameFormat::Constructed,
    })
}
let session = opening().unwrap();
assert_eq!(session.pending_players().count(), 2);
assert_eq!(session.revision(), 0);
```

`GameConfig::references` holds one optional public card per seat. Most games
use `[None; 2]`. For a Dragonlord in seat zero, supply
`[Some(card_by_name("Ignis Rex").unwrap()), None]`. Choose the Unique Dragon
during registration and keep it fixed for the tournament. Store this choice
alongside the deck key. It is a rules reference outside the piles, so the
spellbook can still contain its own copy. Both viewers see
`observation.players[0].reference`. See the [official Dragonlord FAQ](https://sorcerytcg.com/faqs).

Both viewers also see the [Harbinger setup](https://sorcerytcg.com/faqs)
in `observation.players[seat].marked_cast_squares`. Bit `1u32 << sq` marks
a square where that seat can cast at a discount. Treat a missing field in
JSON as zero. Use the current decision for actual cast permissions and costs.

Deck editors can call `DeckRules::validate_reference(avatar, reference)`
separately from pile validation. Deal and recovery check both. Older serialized
configurations omit this field and default to no references. Rust callers
constructing a `GameConfig` literal must provide the field.

Call `GameConfig::validate` to check the first seat and registrations without
consuming the config. `Session::new` and `GameConfig::deal` do this before
shuffling. `SetupError::IllegalDeck` carries the first failing seat and its
violations. Validate both lists separately if both editors need feedback at once.

For deliberately short lists or excess copies, use `Session::for_study` or
`GameConfig::deal_for_study`. These retain structural setup checks including
catalogue references, tokens, avatar type, marks and starting seat.
`DeckSpec::validate_setup` alone does not check the starting seat or avatar
type. Keep study fixtures out of the hosted registration path.

## Hosting a match

Keep one [Session](../src/session.rs) per match. Your server owns the
connection and maps each authenticated participant to a player. The session
owns the game, current revision and any outstanding Atlas commitment.

1. Ask `pending_players()` for the eligible viewers. Both may decide during
   opening. The list is empty after game over.
2. Keep the original `decision(viewer)` on the host. Send its projected fields
   to that viewer with a request ID bound to match, viewer and revision.
   The resource seat from `Decision::seat` can differ from the viewer.
3. Resolve the request ID to the original decision. Submit a zero-based index
   from one of the lists below. Refresh all requests after success, including
   the other player's opening request. A refusal preserves the revision.

| Reply | List on the decision | Meaning |
|---|---|---|
| `Choice::Visible(i)` | `observation().visible_choices` | Seat-visible action, including activated abilities |
| `Choice::Stolen(i)` | `observation().stolen_choices` | Spell held by a Pith Imp, identified without hidden slots |
| `Choice::Special(i)` | `special_choices()` | Cargo IDs or an atlas commitment |

For example, to submit a keep from a trusted local test client, find its
index in the current request. A remote host receives the tagged index from
the player and looks up the original decision by request ID.

```rust
use sorcery_engine::session::*;

fn keep(session: &mut Session, viewer: Player, request: &Decision)
    -> Result<(), SubmitError>
{
    let choices = &request.observation().visible_choices;
    let index = choices.iter().position(|a| *a == Action::KeepHand)
        .ok_or(SubmitError::InvalidChoice)?;
    session.submit(viewer, request, Choice::Visible(index))
}
```

For a search across several zones, the visible choices distinguish hand
positions and cemetery occurrences from spellbook definitions. If searching
the spellbook is optional, submit `SearchSpellbook` before displaying its
results. Refresh the decision and use `ChooseFoundCard` to take a card or
finish empty-handed. That commitment requires a shuffle even if the chosen
card comes from hand or cemetery. A payment can restrict the available zones.

| Search result | What to show |
| --- | --- |
| `SearchPick::Spellbook(card)` | One identity for equivalent eligible copies. The choice index reveals no deck position. |
| `SearchPick::SpellbookOccurrence { card, occurrence }` | One choice per matching copy when taking different copies can change the remaining order. The zero-based occurrence counts matching copies inside the search. |
| `SearchPick::Collection { owner, index, card }` | The selected owner's physical copy. |
| `SearchPick::Hand(index)` or `SearchPick::Cemetery(CemeteryCard { owner, index })` | The occurrence in the indicated pile. |

For example, Forgotten Tomb offers a minion to discard from the top five
spells or a decline. It puts the remaining cards on the bottom. The
viewer receives no offsets into the unread pile. Show a decline only
when the engine offers one.

For an opponent's hand, `players[opponent].revealed_hand` lists the faces
known to this viewer. A private look includes only the cards held at that
moment. Later hidden draws stay hidden, and a disguised play can make
several known faces uncertain. Use `ecs::observation::public_hands` for a
public display. A spectator must never receive a seat's observation.

A public reveal such as Mother Nature's appears in
`players[seat].revealed_spellbook_top` for both players while that card
remains on top. A private peek belongs to the viewer's `known_spellbook`.
Neither field grants permission to cast the card.

For a private deck look, render the viewer's `looked_deck` in the supplied
order. `bottom_first` tells you which end appears first. A
`ChooseLookedDeckCard` slot refers to that list. To display a
`ChooseDeckOrder` choice, read `order.as_slice()` from top to bottom.
For a two-card look, `[1, 0]` swaps the cards. The order contains exactly
the slots being rearranged.

Shapeshift shows the whole look to the caster, including spells that
cannot become the new form. Only eligible forms appear as choices.
During bottom ordering, refresh the remaining cards after each reply.
When selecting successive
`BottomRevealed` cards, each new selection goes below the previous one.
A transformation can prompt for `ChooseDestination` if the old form
occupied several locations. The original controller keeps control even
when another player supplied the replacement card.

The [special choices](../src/session/offers.rs) preserve private information.
A cargo choice groups passengers and artifacts by live IDs. A blind Atlas commitment
consumes one revision. The next request restricts
that viewer to placement or reveal for the chosen source. The underlying
game advances when that follow-up succeeds. Persist both replies.

The optional serialized decision contains `revision`, `seat`, `view` and
`special`. Only the host retains the reply mapping. Never send the game,
raw offers, internal errors or a replay to a client. If `is_supported()` is
false, pause for trusted handling. A nonempty list alone cannot prove full
coverage of a card. The standalone observation helpers have narrower contracts.
They do not issue session requests.

### Labelling shared choices

Match each offered action to the input your player needs to supply.
`Observation::choice_purpose` adds context for the current chooser. It is
optional and can gain new variants. Keep a fallback for the underlying input.

| Input | Example |
| --- | --- |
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

For trusted analysis, call `state.choice_purpose(action)` or
`state.pending_choice_source(seat, action)` on the position **before**
applying the action. Source attribution covers selected live prompts,
including declared draws. An unattributed or suspended reply returns
`None`. Use the issued decision to validate a delayed reply.

### Migrating wake choices

Replace reads of `unit.asleep` with `unit.is_asleep()`. Trusted state builders can call `unit.wake()` to clear sleep. Apply the sleep effect through the engine so each application has a fresh identity. The serialized field names remain `asleep` and `sleep_id`.

Match `Action::ChooseWake { unit_id, wake }` in the visible list. The unit
ID identifies the sleeper. Show the player both offered alternatives.
Declining leaves it asleep. Accepting may open a separate spellbook search
for that player. Refresh the decision before showing any search results.

Older builds used deck slots 0 and 1 for this decision. Those replies are
invalid here. Update exhaustive action matches and restore old replays
with their original build. The private snapshot format for pending
start effects also changed.

### Handling incomplete choices

Use `observe(viewer)` to refresh a waiting player's display. When a reply
is due, use `decision(viewer)` so the client also receives special choices.
A blank visible list can still mean a stolen cast or a special choice is
available. If all three lists are empty for a pending player, preserve the
session and route the position to trusted review. Do not auto-pass.
Test representative positions for every supported interaction. For trusted
diagnostics call `session.unrepresented_actions(&decision)` before submitting.
It checks the current revision, expands legal offers again and returns any
actions without a reply mapping. A blind commitment covers its source's
destinations. An empty result establishes mapping coverage only. Never send
the result or its size to the viewer.

Use `Session::from_study_state(state)` to exercise the hosted interface on a
trusted, constructed position. This starts a new session at revision zero.
Use replay restoration for interrupted matches and outstanding commitments.

### How long to keep each value

| Value | Owner | Reuse until |
| --- | --- | --- |
| Registration key | Deck index | A card, mark, pile membership or avatar changes |
| Ordered deck | Match setup | The deal consumes the list |
| Decision and private replies | Host, per match and viewer | Any accepted reply advances the revision |
| Observation | Viewer | The corresponding request expires |

Compute registration keys when importing lists. Sorting a key discards
within-pile order, so retain the original list for seeded deals.

Build one decision per eligible viewer and revision. When a stolen spell
is available, the engine sorts each public choice together with its private
action. Submission indexes that same list without searching for the spell
again. Keep the original decision on the host even if you serialize the
observation for transport. A public choice alone cannot recover the
private action.

### Handling replies

The [delayed reply example](../examples/delayed_reply.rs) demonstrates a
race that can happen even on a reliable connection. Both seats receive
revision 0. Seat 0 keeps, advancing the session to revision 1. Seat 1's
original keep is now stale even if the menu looks identical. Reissue it
and submit the new decision to reach revision 2.

| `SubmitError` | Host response |
| --- | --- |
| `Stale` | Discard the expired request and check who is pending now. |
| `WrongViewer` | Refuse the request and check the authenticated recipient. |
| `InvalidChoice` | Check the list tag and index against the original request. |
| `Rejected` | Keep the diagnostic private. Inspect the failed resolution before retrying. |

Serialize all writes to a match. On refusal the state and revision are
unchanged. On success invalidate every outstanding ID and persist the
accepted reply before acknowledging it if recovery is required. The host
owns transport, authentication, reconnects and the durability policy.

## Trusted play

### Shared actions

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

### Activations and payments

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

### Applying a decision

Use `game.actions(player)` and `game.apply(player, action)` for trusted play.
Both share one lazily initialised built-in registry across games. See the
[opening example](../examples/opening.rs) for deck setup and independent opening decisions.

```rust
use sorcery_engine::session::{GameState, Phase};

fn advance_after_opening(game: &mut GameState) -> Result<(), &'static str> {
    if matches!(game.phase, Phase::Mulligan | Phase::Over) {
        return Err("expected a turn in progress");
    }
    let player = game.action_player();
    let offers = game.actions(player);
    let action = offers.first().ok_or("no candidate action")?;
    game.apply(player, *action)
}
```

This example chooses the first candidate. Trusted callers own rollback on
error. A session applies to a private copy before publishing the new state.
The low-level `create_game*` constructors assume valid inputs.
`DeckSpec::validate_setup` alone does not check the avatar type or first seat.

For reusable action buffers, custom hooks or traces, pass an explicit
`StaticScriptRegistry` to the corresponding `_with` functions.
For simulations that deliberately omit registered hooks, pair
`actions::expand_actions_without_hooks` (or `expand_actions_into_without_hooks`)
with `engine::apply_action_without_hooks`. The older names `expand_actions`,
`expand_actions_into` and `apply_action` remain aliases with the same behaviour.

## Policy simulations

Start with a freshly dealt game in `Phase::Mulligan`. The runner expects
this phase and internally checks the limits with `expect`. Validate external
inputs first. Reuse a `StaticScriptRegistry::build()` across a batch.

| Callback | What to implement |
| --- | --- |
| `opening` | Select an opening action for each seat. |
| `choose` | Return an action for the current player. Fill the supplied action buffer if your policy needs offers. The runner clears it before the call. |
| `observer` | With tracking enabled, record the acting player, action, before and after states, hook hits and any offers supplied by the policy. |

The [match runner](../src/simulation.rs) dispatches both seats through these
callbacks. Use the player argument to select a policy. Call
`simulation::run::<true, _>` for tracking or `simulation::run::<false, _>`
to skip observation. The callbacks have access to hidden state.
Validate limits with `GameLimits::validate` before running. The format must
match the deal and the cap must fit u16. Both opening actions reach the
observer and consume none of the cap. Offer slices may be empty.
Use a seat-specific observation for an untrusted policy. An action cap or
draw-pass cutoff is a simulation limit, separate from a rules-defined draw.

Here is a minimal harness for testing the runner. It keeps both hands and
selects the first candidate at each step. Replace that selection with your
policy. The explicit registry ensures that enumeration and resolution use
the same hooks.

```rust
use sorcery_engine::{StaticScriptRegistry, actions::expand_actions_into_with,
    session::{Action, GameState, Phase}, simulation::{self, GameLimits, GameOutcome}};

fn trial(game: GameState, rules: &StaticScriptRegistry) -> Result<GameOutcome, &'static str> {
    if game.phase != Phase::Mulligan {
        return Err("expected a fresh deal");
    }
    let limits = GameLimits { format: game.format, action_cap: 256, draw_pass_rounds: 8 };
    limits.validate(&game)?;
    Ok(simulation::run::<true, _>(
        game, limits, rules,
        |_, _| Action::KeepHand,
        |_, state, player, offers, _, _| {
            expand_actions_into_with(state, player, rules, offers);
            *offers.first().expect("test policy requires a candidate")
        },
        |_, player, action, _, hits, _| {
            println!("seat {player} chose {action:?}, {} hooks fired", hits.len());
        },
    ))
}
```

This test policy assumes a nonempty candidate list. For positions where
you must pause on an empty list, use the trusted action loop instead.

Separate `Victory`, `DeckOut` and `RulesDraw` from budget outcomes in your
reports. `DrawPass` classifies an idle streak at the cap. `ActionCap`
means the budget expired without that classification. `Blocked` includes
the rejected action and diagnostic in `GameOutcome::blocked`. Retain the
seed, input order and policy version for investigation.

To compare two plays at one decision, clone the same trusted `GameState`
for each candidate, apply each on its own branch and discard refused
branches. Continue with the local action loop. The match runner requires
a fresh opening. A search policy that can inspect the entire state can see
future draws, so use seat projections when measuring player-visible play.

## Recovery and diagnostics

With `ecs-replay`, start with `Session::recording(config, build)`, persist
`session.replay()` privately and use `Replay::restore` with the same independently
pinned build ID covering source, registry and catalogue. Schema 1 records the
deal and ordered accepted list indices. Choice ordering is build-specific.
Typed activations, private looks and payment choices change action shapes
and can change the number and order of replies. Keep older logs with the
build that produced them. Authenticate logs before loading them and issue
new requests after restoration.

For example, this recovery check uses an in-memory log. In an application,
serialize the borrowed log before dropping the original session, then load it
as an owned `Replay` from authenticated storage.

```rust
use sorcery_engine::session::*;

fn recover(log: Replay, pinned_build: &str) -> Result<Session, ReplayError> {
    let restored = log.restore(pinned_build)?;
    for viewer in restored.pending_players() {
        let request = restored.decision(viewer).unwrap();
        assert_eq!(request.revision(), restored.revision());
    }
    Ok(restored)
}
```

A replay reconstructs the match by reissuing choices. The build ID is a
value the host supplies and checks. Choose it independently of the uploaded
log. Keep the original ordered decks and treat the log as secret. For crash
recovery, test a restore between a blind Atlas commitment and placement as
well as after ordinary actions. See the [log implementation](../src/session/replay.rs).

For an investigation, use `ecs::snapshot::attempt` in place of the usual apply
call. It performs the attempt itself. The resulting record can expose both
hands and unread piles. For a cheaper measure, count `effects::TraceHit`
entries and clear the buffer after each attempt. A hit means a hook fired,
which does not establish that it changed the outcome.

The default build supports lightweight hook traces. For full, privileged
action records, see [telemetry](../spec/telemetry.md).

```sh
cargo run --locked --features ecs-replay --example telemetry > opening.jsonl
```

## Named card targets

Use `sorcery_engine::cards::named` for the explicit targets exposed by the
catalogue. For example, Peculiar Port references `named::HorribleHybrids`
and Avatar of Fire uses `named::Fireball`. These are `CardId` constants.
Their numeric values can change when the catalogue is regenerated.
Use `card_by_name` for external input. A card ID identifies the definition,
so use the unit ID to distinguish two copies in the realm.

## Inspect a reveal rule

The [Lilith example](../README.md#inspect-a-card-rule) uses an automatic
summon. Mother Nature offers her controller a choice at the start of a turn.

```rust
use sorcery_engine::{cards::card_by_name, reveal::*};

let rule = reveal_top(Controller).minions(MaySummonHere);
assert_eq!(card_by_name("Mother Nature").unwrap().start_reveal(), Some(rule));
```

For a subtype filter, use the same union in both kinds of selector.

```rust
use sorcery_engine::{ongoing::nearby, reveal::*, tribes::{Beast, Undead}};

let rule = reveal_top(Opponent).matching(Undead | Beast, SummonHere).rest(Bottom);
let bonus = nearby().other().matching(Undead | Beast).gain_power(1);
```

`Undead & Beast` requires both types. `!Undead` excludes every Undead,
including dual-type minions. Combine two unions with `&` or negate a union
with `!`. These filters always exclude non-minions.

For a constant declaration use `.filtered(Filter::Any(Undead.or(Beast)), SummonHere)`
with `Filter` from `sorcery_engine::tribes`. The union checks one mask, so a
minion with both types matches once. Reveals use the catalogue's printed
subtype mask. Continuous bonuses use effective types in play.

`rest` selects a destination for unmatched cards. It defaults to the top of the
same spellbook. A matching minion remains in the matched group even when its summon
is optional and declined. The engine resolves the controller, original owner
and location from the trigger. Constructing a rule does not register a new
card or change the compiled catalogue.

## Source layout

Under `src/`, use `casting/` for costs and placement, `combat/` for attacks, `damage/` for
prevention and redirection, and `movement/` for travel. The `turn/` and
`resolution/` modules order decisions. Frame storage and checked world
operations live in `ecs/`. The `catalog/` directory holds handwritten card
rules. Only the generator writes `generated/`. Tests use mechanic names
and the evidence index tracks their Rust module paths.

### Finding a card and its rules

From the engine root, search by printed name. For example, run

```sh
rg -n -F 'Swiven Scout' src/generated spec/clauses.tsv
```

[The definitions](../src/generated/cards.rs) give its stats and movement.
[The permissions](../src/generated/rule_permissions.rs) bind
`EncounterRule::RevealHandInMovementRange`. This continuous rule has no
cast instructions. The [clause ledger](../spec/clauses.tsv) points to the
implementation and the tests for each part of the card.

For a deck browser, `card_by_name("Swiven Scout")` returns the definition
reference for the current build. Call `reveals_hand_in_movement_range()`
on that reference to inspect the printed capability. During play, display
the observation's `revealed_hand` and `revealed_hand_backs`. The engine
accounts for control changes, silence, disability and reachability.
Never use a printed capability alone to authorize access to a hand.

## Verify an integration

Run the examples and tests from the engine checkout.

```sh
cargo run --locked --example delayed_reply
cargo run --locked --example opening
cargo test --locked --features ecs-replay
./verification/check.sh
```

The last command requires Elan, Python 3 and a POSIX shell. See the
[verification guide](../verification/README.md) for model boundaries and
the [specification](../spec/README.md) for rules, rulings and regression evidence.

Before enabling a card pool, exercise registration errors, simultaneous
opening replies, a response from the other seat, private choices and a
terminal game. For each, check who can see the request and whether a
rejected reply leaves the revision unchanged. If you persist logs, compare
the pending decisions after restore and reject pre-restore request IDs.
