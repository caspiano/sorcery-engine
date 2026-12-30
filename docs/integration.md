# Integrating the Sorcery engine

[Overview](../README.md) · [Deck registration](#deck-registration) · [Hosting](#hosting-a-match) · [Event log](#event-log) · [Local play](#trusted-play) · [Simulation](#policy-simulations) · [Replay](#recovery-and-diagnostics) · [Action reference](actions.md)

The central unit of interaction is a **decision**. A turn can contain many
decisions. The seat that responds to an effect can differ from the active
seat. Let the engine tell you who can act after each reply. A UI that only
alternates seats will miss responses during opening and interruptions.

| If you are building | Read these sections |
| --- | --- |
| A deck builder or importer | [Deck registration](#deck-registration) · [Inspect a reveal rule](#inspect-a-reveal-rule) |
| A game server or tabletop client | [Hosting a match](#hosting-a-match) · [Event log](#event-log) · [Action reference](actions.md) |
| A bot, simulator or analytics tool | [Trusted play](#trusted-play) · [Policy simulations](#policy-simulations) · [Recovery and diagnostics](#recovery-and-diagnostics) |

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

## Optional tournament rules

The [Codex tournament example](https://sorcerytcg.com/codex/c50ff53f-9b65-4695-8cf5-082a2a890106) gives the
second player a private look after both mulligans. A separate [death blow rule](https://sorcerytcg.com/codex/2cffd099-b5f5-4af6-9ce9-966ac6d1306c)
allows play to continue after simultaneous death blows. Both are off by
default and work with any deck format. Agree on the rules before dealing.

```rust
use sorcery_engine::session::{GameConfig, Session, SetupError, TournamentRules};

fn event(config: GameConfig) -> Result<Session, SetupError> {
    Session::new_with_rules(config, TournamentRules {
        second_player_look: true,
        ignore_simultaneous_death_blows: true,
    })
}
```

For local play use `config.deal_with_rules(rules)`. With `ecs-replay`,
`Session::recording_with_rules(config, rules, build)` saves the options
alongside the deal. Logs without options use the standard rules.

After both mulligans, the second player can decline with
`ChooseDeck { deck: None }` or choose a nonempty pile. Only that player
sees its top card in `known_atlas` or `known_spellbook`. `ChooseBottom`
keeps the card on top or sends it to the bottom. The prompt uses
`Phase::Start` at turn zero. Turn one begins after the choice or immediately
if both piles are empty. Use `pending_players()` to route these decisions.

If both Avatars receive a death blow in one batch after prevention and
replacement effects, the standard result is a draw. With the event rule
enabled both stay at death’s door. A later single death blow can win the game.

## Hosting a match

Keep one [Session](../src/session.rs) per match. Your server owns the
connection and maps each authenticated participant to a player. The session
owns the game, current revision and any outstanding Atlas commitment.

1. Call `pending_players()` to find the eligible viewers. Both seats can decide
   during opening. The list is empty after the match ends.
2. Keep the original `decision(viewer)` on the host. Send its projected fields
   to that viewer with a request ID bound to match, viewer and revision.
   `Decision::seat()` can differ from the viewer.
3. Resolve the request ID to the original decision. Submit a listed reply,
   a selected route or a subset from an offered cargo group. Refresh all requests after success,
   including the other seat's opening request. A refusal preserves the revision.

| Reply | List on the decision | Meaning |
|---|---|---|
| `Choice::Visible(i)` | `observation().visible_choices` | Seat-visible action, including activated abilities |
| `Choice::Stolen(i)` | `observation().stolen_choices` | Spell held by a Pith Imp, identified without hidden slots |
| `Choice::Special(i)` | `special_choices()` | Cargo IDs or an atlas commitment |
| `Choice::Cargo { .. }` | `cargo_groups()` | One simultaneous subset selected with `cargo_choice` |
| `Choice::Route { .. }` | `observation().visible_choices` | A voluntary route built with `route_extensions` and matched by `route_choice` |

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

Read `auras[i].tapped` independently of its animation. An aura can stay
tapped when its unit form expires, including when it changes controller.
In serialized observations an absent `tapped` field means false.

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
the slots being rearranged. At Crossroads and Kelp Cavern the first slot
goes on top of the deck and the remaining slots go on the bottom, in the
specified order from top to bottom. Selecting just a card with
`ChooseLookedDeckCard` preserves the relative order of the other cards.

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

When more than 65,535 cargo combinations are available, use
`decision.cargo_groups()`. Each menu lists a carrier, direction, sorted IDs
and passenger limit. Send the selected IDs to the host, which calls
`decision.cargo_choice(group, &artifacts, &passengers)` and submits the
result against that decision. Never convert board slots into client IDs.

The serialized decision contains `revision`, `seat`, `view`, `special` and
an optional `cargo` array. Only the host retains the reply mapping. Never send the game,
raw offers, internal errors or a replay to a client. If `has_choices()` is
false, pause for trusted handling. A nonempty list alone cannot prove full
coverage of a card. The standalone observation helpers have narrower contracts.
They do not issue session requests.

### Event log

After an accepted submission, read viewer-safe events with
`session.events_since(viewer, since_revision)` or `session.last_events(viewer)`.
Pass a `Player` directly (through `From<Player> for Viewer`),
`Viewer::spectator()` for a public-only feed, or
`Viewer::spectator_with_hands([bool; 2])` for opt-in hand reveals. Hidden zone
moves set `card` to `None` and keep the `Spellbook` or `Atlas` card back.

```rust
use sorcery_engine::session::*;

let deck = DeckSpec {
    avatar: card_by_name("Magician").unwrap(),
    spellbook: vec![card_by_name("Grey Wolves").unwrap(); 60],
    atlas: vec![],
    collection: vec![],
};
let mut session = Session::new(GameConfig {
    references: [None; 2],
    decks: [deck.clone(), deck],
    first_player: 0,
    seed: 17,
    format: GameFormat::Constructed,
}).unwrap();
let p0 = Player::try_from(0).unwrap();
let req = session.decision(p0).unwrap();
let keep = req.observation().visible_choices.iter().position(|a| *a == Action::KeepHand).unwrap();
session.submit(p0, &req, Choice::Visible(keep)).unwrap();
assert!(session.events_since(Viewer::spectator(), session.revision()).is_empty());
```

### Choice and operand details

See the [action and operand reference](actions.md) for labelling shared
choices (`Observation::choice_purpose`), random outcomes, controlled turns,
and wake choice migration.

### Resolving effects and responses

Show `pending_casts` to both seats while a paid spell waits for cast
triggers. Each pair gives the controller and declared spell. An outer
spell precedes a nested one. The pair leaves the list when the spell
starts resolving, even if its effect still has decisions to make.
Use each new decision to find the current chooser and legal replies.

For example, Teleport targets a site when cast. A cast reaction may
remove the site or change which allies are eligible. Only after the
reaction finishes does the caster choose an ally and a placement. The
[action reference](actions.md#declaring-a-spell) covers the new replies.

During defense, a moving guard can arrive and trigger an effect before
another guard is chosen. Submit an offered `ChooseDefender`, resolve any
resulting prompts, then check the updated choices. A `Defend` mask
includes the guards already committed. Its bits correspond to the unit
slots of this decision. Never reuse an earlier mask after a unit leaves.

### Choosing a movement route

A flying minion with Seven-League Boots can reach the same site along many
different paths. A decision offers representative routes to keep its size
bounded. During Move and Attack or a defender's route choice, start with
`MovePath::default()` and ask the host for extensions. Each returned path
adds one step. Show its `destination()` as a possible next stop. The player
can explore different paths using the same decision until they submit one.
For a Move and Attack activation with zero steps, submit the offered empty
`MoveByPath`. The unit taps and can still attack where it stands.

This helper submits up to `MovePath::CAPACITY` steps (currently 27). Use
it for a complete short route or the first 27 steps of a longer one.

```rust
use sorcery_engine::{grid::Loc, session::*};

fn via(session: &mut Session, player: Player, decision: &Decision,
       unit: u16, stops: &[Loc]) -> Result<(), SubmitError> {
    let mut path = MovePath::default();
    for &stop in stops {
        path = session.route_extensions(player, decision, unit, path)?
            .into_iter().find(|p| p.destination() == Some(stop))
            .ok_or(SubmitError::InvalidChoice)?;
    }
    let reply = decision.route_choice(unit, path).ok_or(SubmitError::InvalidChoice)?;
    session.submit(player, decision, reply)
}
```

The host checks the viewer, revision, unit and route. Short paths resolve
immediately. A full voluntary prefix leaves the unit in place and untapped
until its controller finishes declaring the route. Refresh the decision
after every submission. Use `Choice::Visible(i)` for the offered operations.

| Visible action | Effect |
| --- | --- |
| `ChooseStep { dest: Some(next) }` | Add one destination to the declaration. |
| `FinishSelection` | Commit the entire route and begin movement, even if more steps were available. |
| `ChooseStep { dest: None }` | Discard a prefix that ends away from a required destination and choose a route again. |

For example, Sir Pelleas can declare 28 free steps across water by
submitting 27, choosing the last step and then selecting `FinishSelection`.
Every step still counts toward the ban on repeating a directed edge.
Defenders must finish at the attack. Compulsory attack destinations also
apply when extending a route. These restricted declarations require a
reachable path and resolve immediately if the full prefix cannot continue.

The route menu accounts for ongoing effects such as Silence. It cannot
predict arrival triggers. For instance, a player can declare a surface
step onto water and a step from there to an adjacent underwater location
if they expect Mariner's Curse to submerge the unit on arrival. The menu
offers no such shortcut. Construct the explicit path with
`MovePath::from_steps` and submit it with `decision.route_choice`. A short
hosted route must still match an offered destination. A trusted caller can
use `Action::MoveByPath` directly. A destination request (`MoveUnit`) must
always be reachable.

When the next observation has `ChoicePurpose::ContinueRoute { unit_id }`,
the player can also submit additional nonempty chunks of up to 27 steps
through `route_choice` for that same unit. Each chunk appends to the
declaration. A duplicate directed edge within or across chunks rejects
the whole reply. If the route relies on a future trigger, individual
step suggestions stop, but explicit chunks and `FinishSelection` remain
available. No trigger resolves during declaration.

On commitment the engine taps the unit and checks each step against the
current position. If the Curse fails to submerge the unit, it stops after
the first step. Refresh the decision for entry effects and any subsequent
attack choice.

### Handling incomplete choices

Use `observe(viewer)` to refresh a waiting player's display. When a reply
is due, use `decision(viewer)` so the client also receives special choices.
A blank visible list can still have stolen casts, special choices or cargo
groups. If `has_choices()` is false for a pending player, preserve the
session and route the position to trusted review. Do not auto-pass.
Test representative positions for every supported interaction. Call
`session.check_projection(&decision)` before submitting to detect a stale
request, no choices, incomplete coverage or an illegal visible action.
The audit expands once to check coverage and visible legality. The host can inspect missing
offers with `session.unrepresented_actions(&decision)`. A blind commitment
covers its source's destinations. Keep diagnostics and counts private.
Successful projection only establishes coverage of the current offers.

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

The [stale decision example](../examples/stale_decision.rs) demonstrates a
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

The [action vocabulary](../src/actions/types.rs) lives in
`sorcery_engine::actions` alongside legal move generation (with
`sorcery_engine::engine` re-exports preserved). See the
[action and operand reference](actions.md) for card-specific operands
(`PullApart`, `ActivateAbility`, `ActivateSite`, prevention, volleys, and
`CastResponse`).

### Applying a decision

Import `sorcery_engine::prelude::*` for local play or use `game` for explicit
imports. Start with a checked deal as in the [opening example](../examples/opening.rs).
The opening can have two pending decisions. During a controlled turn,
`player()` identifies the chooser and `seat()` identifies whose resources
they use. Query again after every move.

```rust
use sorcery_engine::prelude::*;

fn step(game: &mut GameState) -> Result<bool, ActionError> {
    let Some(decision) = game.pending_decisions().next() else { return Ok(false) };
    let player = decision.player();
    let Some(action) = decision.actions().first().copied() else { return Ok(false) };
    game.apply(player, action)?;
    Ok(true)
}
```

`actions` and `apply` share the built-in registry. For a custom registry,
pair `actions_with(player, rules)` with `apply_with(player, action, rules)`.
Reuse a vector with `actions_into` or `actions_into_with`. To collect hook hits
call `apply_traced(player, action, rules, &mut trace)` and clear the trace
between moves. Only use the low-level `*_without_hooks` functions in
fixtures that deliberately omit scripts.

Match `ActionError` variants to handle refusals. Log the diagnostic privately.
A rejected local action can mutate the position. Discard the failed branch
or use `Session` for transactional submission.

For an external catalogue index, use `CardId::try_from(index)` with a
`usize` or `u16`. Check an existing ID with `try_def()`. Use
`CardMark::try_from(*b"A1")` for a printed coordinate and
`card.with_mark(mark)` to check the card accepts that mark.

### Selecting cargo by live ID

For trusted play, `grouped_actions(player)` returns ordinary actions in
engine order and a separate list of cargo groups. Each group describes one
carrier and direction. Use `artifacts()` and `passengers()` to list eligible
IDs and `passenger_limit()` to bound the selection. This avoids building
every subset when a player already knows which items to move.

```rust
use sorcery_engine::prelude::*;

fn pickup(game: &mut GameState, player: PlayerId, carrier: u16,
          artifacts: &[u16], passengers: &[u16]) -> Result<(), ActionError> {
    game.apply_cargo(player, carrier, true, artifacts, passengers)
}
```

Use `false` to drop. Empty, duplicate, ineligible or oversized selections
return `ActionError::InvalidChoice`. The IDs are resolved against the current
position immediately before execution. With custom hooks, pair
`grouped_actions_with` with `apply_cargo_with`. A raw action obtained from
`CargoGroup::select` contains position-specific masks. Discard it after
any mutation, including a reorder of the same units.

### Standalone damage and strikes

`engine::strike_unit` and `effects::deal_damage_from` can pause for redirection, modifier
order or prevention. Start a hit only when no decision is pending.
Use `state.response_player()` to find the chooser and `state.actions(player)`
to list the replies. Submit each reply with `state.apply(player, action)`.
A second hit cannot replace an unanswered decision.

If a strike resolves immediately, call `engine::check_state_based_with`
to settle deaths before a follow-up strike or a return to rest. Resolve
any resulting decisions before continuing. After the last instruction,
call `engine::finish_action` to settle the effect and any forced turn change.
The action API already calls it after a reply.

### Checked world edits

For study positions, `effects::try_move_unit_to` accepts a checked `UnitId`
and `Location` and reports a `MoveFault`. For fixed-capacity component
pools, `try_push`, `try_insert` and `try_extend_from_slice` reject invalid
writes without changing the existing contents. Their infallible counterparts
panic on overflow. Prefer `ecs::lifecycle::spawn_batch` for new entities.

## Policy simulations

`policy_actions_with` and `policy_actions_into_with` preserve exhaustive order
up to 65,535 cargo combinations. Above that limit, policy candidates include
individual items and full loads. Simulations use this same policy subset.
Use grouped actions to consider arbitrary loads on crowded boards.
The exhaustive `actions` family can require exponential memory.

The [match runner](../src/simulation.rs) takes a fresh deal. It returns
`SimulationError` for an invalid opening, format or action budget.
Without explicit limits the runner uses the deal's format and a cap of
65,535 actions. A bare count such as `.limits(256usize)` selects Constructed.
For Limited, pass `GameLimits` with the deal's format, action cap and idle rounds.
Select a custom registry before installing the policy. Both seats keep
by default. The optional observer enables tracing. All callbacks have
access to private information.

```rust
use sorcery_engine::{prelude::*, simulation::{GameOutcome, SimulationError}};

fn trial(game: GameState, rules: &StaticScriptRegistry) -> Result<GameOutcome, SimulationError> {
    Simulation::new()
        .registry(rules)
        .limits(256usize)
        .opening(|_| Action::KeepHand)
        .policy(|mut turn| turn.legal_actions()[0])
        .observer(|event| {
            println!("player {} chose {:?}, {} hooks fired",
                event.player, event.action, event.trace.len());
        })
        .run(game)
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

## Semantic queries

Generate a report from the same engine revision as your application.

```sh
cargo run --locked --example codegen -- --analysis > analysis.json
```

Enable the `analysis` feature to query this file without embedding it in
each game. `card` takes an exact catalogue name. `occurrence` takes an
instruction ID. `impact` accepts either and returns the compiler's dependency
summary. Use `readers`, `writers`, `invalidated_by`, `emitters` and `listeners`
to search by resource or event. These are static dependencies. Use a
game trace to see which hooks actually ran.

```rust
# #[cfg(feature = "analysis")]
fn inspect(bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let report = sorcery_engine::analysis::Analysis::from_slice(bytes)?;
    for (id, _) in report.card("Riptide") {
        println!("{id} {:?}", report.impact(id));
    }
    Ok(())
}
```

## Recovery and diagnostics

With `ecs-replay`, the `replay` module groups recovery logs, snapshots and
random tapes. Start with `Session::recording(config, build)`, persist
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

# #[cfg(feature = "ecs-replay")]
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

Both seats can see `players[i].hand_backs`, the totals for all cards in
the hand grouped by back. These totals already include revealed faces and
the anonymous cards counted in `revealed_hand_backs`. They disclose no
hand order. Both players can also review `players[i].banished` at any time.
The corresponding `hand_count` and `banished_count` fields remain available.

## Verify an integration

Run the examples and tests from the engine checkout.

```sh
cargo run --locked --example stale_decision
cargo run --locked --example opening
cargo test --locked --features ecs-replay
```

The last command compares the engine with Lean models, so it requires Elan. See the
[verification guide](../verification/README.md) for model boundaries and
the [specification](../spec/README.md) for rules, rulings and regression evidence.

Before enabling a card pool, exercise registration errors, simultaneous
opening replies, a response from the other seat, private choices and a
terminal game. For each, check who can see the request and whether a
rejected reply leaves the revision unchanged. If you persist logs, compare
the pending decisions after restore and reject pre-restore request IDs.
