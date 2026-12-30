# Models and engine comparisons

See the [verification guide](README.md) for commands and the [limits](limits.md)
for what a passing run can establish. The [Rust harness](../tests/lean/main.rs)
builds the Lean library once. Some comparisons use fresh [trace output](traces/).
Others check it against [saved rows](fixtures/) that separate Rust gameplay
tests also read.

| Topic | Reference |
| --- | --- |
| Proofs | [Dependencies](#compiled-proof-dependencies), [Lean models](#lean-models) |
| Interruptions | [Arrivals](#simultaneous-enemy-arrivals), [participants](#frozen-participants-and-live-destinations), [priority](#decision-priority), [traces](#differential-traces) |
| Ongoing effects | [Conditional control](#power-and-conditional-control), [layer order](#order-of-ongoing-effects), [whole boards](#whole-boards) |
| Combat, movement and costs | [Generated boards](#generated-boards), [targeting](#two-step-spell-targeting), [model boundaries](#outside-the-models) |
| Hands and piles | [First turn](#first-turn-and-draw-decisions), [reveals](#spellbook-reveals), [mulligans](#mulligan-order), [shuffle](#shuffle) |
| Rust checks | [Game properties](#game-properties), [card evidence](#card-evidence) |

## Compiled proof dependencies

After building, run `lake env lean -DwarningAsError=true Audit.lean` in
`verification` to inspect every imported Sorcery theorem, including generated
lemmas. The `proofs_rely_only_on_the_standard_axioms` test runs this. Every model file under
`Sorcery/` must be imported by the library. Lean's `collectAxioms` checks
transitive dependencies against `propext`, `Classical.choice` and `Quot.sound`.
The audit rejects local safe axioms even when unused. It allows unsafe compiler
specializations outside proofs. Counts include generated declarations and
the root module. This checks proof assumptions within Lean. Correspondence
with Rust still depends on the comparisons below.

## Simultaneous enemy arrivals

[Arrivals](Sorcery/Arrivals.lean) projects one batch onto a site. Each unit
contributes one Boolean indicating whether it entered as an enemy. For any
list length, the second sighting flag is equivalent to at least two true
entries, and a lone entrant is equivalent to exactly one. Both results are
invariant under permutation.

[ArrivalTrace](traces/ArrivalTrace.lean) enumerates four ownership pairs for two
sites and six states per unit for three units. The states combine either
controller with staying put or entering either site. Each line of
[arrivals.txt](fixtures/arrivals.txt) gives two owners and three unit codes, then a repeat flag
and victim index per site (3 means none). Rust checks the input sequence and
uses the displacement planner to prepare each batch. It compares the
entrant IDs, group mask, survivors, spent site triggers and hand sizes.
Each case runs through summon, teleport arrival and forced movement
resolution for both active seats and four policies (each seat always
discards or always takes damage), for 20,736 executions.

The model assumes the enemy and arrival predicates. It does not verify
the rules for choosing destinations, the teleport planner, alternating
responses by one player, protection or mid-resolution control changes.
Separate Rust scenarios cover carriers and a synthetic horizontal unit
whose second portion enters the site.

## Frozen participants and live destinations

[FrozenSelection](Sorcery/FrozenSelection.lean) proves a membership test for
each selection window. A pair is offered exactly when it is currently eligible,
its ID was in the initial group and no previous choice consumed that ID.
The live candidates can change arbitrarily between windows. This assumes stable
IDs and treats consumption as selection, even if the step later fails.

[FrozenSelectionTrace](traces/FrozenSelectionTrace.lean) supplies candidate steps for
a fixed board. The first column of [frozen-selection.txt](fixtures/frozen-selection.txt) gives the push order
for Army of the Dead (0), Foot Soldier (1) and Wall of Ice (2). The next three
columns give the `ID:square` pairs before each push. Moving the wall opens the
step to square 8. The Army leaves a Skeleton (3) which can never join this cast.
The Rust test compares the full offer multiset at all 18 windows, ignoring menu
order, and checks completion. The proof assumes the geometry and live candidate
calculation. It makes no claim about which order a player chooses.

## Decision priority

[Resolution](Sorcery/Resolution.lean) models the ordered list of currently
answerable decisions. A valid reply removes exactly the head and preserves
the remaining list. A different seat cannot answer on behalf of the head
even if a suspended decision accepts the same action.

[PriorityTrace](traces/PriorityTrace.lean) enumerates all 729 assignments of seat
0, seat 1 or absence (2) to Common Sense, buried magic, cemetery,
Collection access, permanent actions and identity control, in that order. The first field of [priority.txt](fixtures/priority.txt) encodes
these assignments. Each later pair gives a route index and its answering
seat. The final two routes share a decline action.

The Rust test in [access.rs](../src/ecs/access.rs) creates a real Skeleton Mage Genesis
when requested and layers synthetic prompts to exercise the dispatcher.
It checks pending windows, seats, offers, refusals and the sequence after
each decline. The model assumes the priority order and covers declines
without new child effects. It does not establish reachability of every
combination or prove the Rust implementation correct.

## Power and conditional control

[PowerControl](Sorcery/PowerControl.lean) separates the controller before
power modification from the final controller. It models nonnegative power,
additive nearby bonuses and one optional effective Piper. The multi-source model selects the newest active Piper from an ordered list.
Earlier control, position, silence and source timestamps remain inputs.
See the [Codex layer example](https://sorcerytcg.com/codex/aa624e74-7c3e-4622-8471-03e05b576c52).

For a Skeleton with only the Piper side offering a bonus, assigning control
to that side would make the Skeleton too strong to take. Leaving it with
the other player would make it weak enough to take. Lean proves the circular
rule has no solution here and the ordered rule has one unique result.
With the bonus on the original side instead, either controller satisfies
the circular rule. For an opposing Piper, `feedback_classification` gives
the exact conditions for zero, one or two fixed points. This classifies
the alternative reading within the model. The player has no choice of
controller under the ordered rule.

The columns of [power-control.txt](fixtures/power-control.txt) are prior seat, Piper seat (2 means absent),
seat 0 and seat 1 Bannerman counts, final seat and power. The
[compiler check](../codegen/analysis/interactions/power_control.rs) extracts
the timing and operands from the typed terms. It compares each allied
power grant and power-limited control grant with generated Rust by printing,
layer, role, scope and amount, preserving duplicates. It passes a nearby
allied bonus and a threshold of one to Lean. One pair must reproduce all
54 rows used by the Rust gameplay test. It assumes that source
eligibility, geometry and type filtering have already been resolved.
The Rust test uses real units in both entry orders, repeats settlement and
removes the bonuses. The fixture starts with owner equal to prior controller.

The [power-removal.txt](fixtures/power-removal.txt) rows start with the Skeleton owner and three Piper
seat bits (oldest in bit 0). Each row then gives controller and power for
live masks 0 through 31. Bits 0–2 select those Pipers and bits 3–4 select
the two seats’ Bannermen. Rust removes the five sources in every order,
checking all 326 prefixes per row, including the initial board. This checks
that storage compaction and prior control changes preserve the result for
the surviving sources. The [timestamp deduction](../spec/authorities.md#layers) assumes independent
eligible sources with fixed controllers. Rust separately tests simultaneous
entry via Boneyard with each seat active.
These comparisons do not prove equivalence for arbitrary game states.

## Order of ongoing effects

`codegen --layer-rules` exports every layered write in the catalogue with its
inputs. [LayerOrderTrace](traces/LayerOrderTrace.lean) reads that export and lists
effects whose inputs can change after they apply. New cards need no Lean code.

[LayerOrder](Sorcery/LayerOrder.lean) assigns each effect its layer from the
[Codex](https://sorcerytcg.com/codex/aa624e74-7c3e-4622-8471-03e05b576c52)
and moves conditional effects to just after the layer they depend on. The
trace stops if that places any of six Codex examples wrongly.
`undisturbed_inputs_are_final` proves that an effect with no finding keeps the
inputs it used, for any card text and any timestamp order within a layer. The
proof covers the exported inputs. It cannot see one the projection omits.

The columns of [layer-order.txt](fixtures/layer-order.txt) are status, later effect, value it changes, its
layer, earlier effect, value that one writes, its layer, and loop. `6+` means
just after layer 6. `published` rows follow the Bannerman example. A `review`
row also has a definite published order, but the final board may contradict the
earlier card's text. A loop of `none` means applying the earlier effect again
afterwards cannot disturb the later one. `direct` and `via` rows could repeat.
These are candidates. Guards may rule out a board containing both effects.
A triggered or activated ability read its conditions when it resolved, so only
the conditions of passive abilities can go stale.

[layer-review.txt](fixtures/layer-review.txt) records a verdict for each `review` row and
the Rust scenario that shows it on a board. A dash means the code was read but no
scenario covers the pair. A test fails if a row has no verdict.

| Verdict | Rows | Meaning |
| --- | --- | --- |
| `earlier-layer` | 13 | The earlier effect keeps what it read, as the published order says. Bannerman's power in the Codex works this way. |
| `on-use` | 23 | The rule limits an action, so it is checked when a player acts. This is our reading. |
| `final-control` | 9 | The effect follows whoever controls its source once control settles. This covers mana, threshold, Land Deed, and a King taken by Pied Piper, whose subjects go with him. The Codex says this of a King taken by Mesmerism. Applying it to Pied Piper, mana and threshold is our reading. |
| `cannot-meet` | 4 | No board lets the later effect change what the earlier one read. |

Three kinds of row are left out. Effects in the same layer use timestamp order.
Adding or removing an ability applies ahead of that ability's layer.
Permission to enter or leave somewhere does not alter the current board.
Replacement effects are outside the layers. The Codex
[Damage](https://sorcerytcg.com/codex/d54c08da-2107-484a-9f68-123bb62581b5)
entry orders damage modifiers by active player, then non-active player.

## Whole boards

[Board](Sorcery/Board.lean) works out who controls each unit, which are silenced and
their power, with every ongoing effect on the board at once. It names no card.
`codegen --board-rules` exports the typed rules of 497 of the 538 minions from the
card definitions, and four worked examples from the Codex check the model.

The `ongoing_effects_on_whole_boards` test deals 4,000 boards, plays Mesmerism on
some of the minions and compares every unit. A failure shows the smallest board
and counts the cards that differ. Cards with new rules of these kinds join without
any Lean code.

The model assumes that the exported rules say what the card says. It places units
on the surface with a site on every square, and has no artifacts, Auras, large
units or deaths. The other 41 minions have effects that are not typed rules of
these kinds. That subjects follow a King taken by Pied Piper is our reading.

## Generated boards

Each of these models lists boards together with every result the rules allow.
A Rust test sets up each board in the engine, tries every reply the engine
offers and compares the full set of results. Both a missing result and an
extra one fail the check. Rules come from the [Codex](https://sorcerytcg.com/codex)
entries named in each model.

| Model | Rules | Compared with the engine |
| --- | --- | --- |
| [Damage](Sorcery/Damage.lean) | Modifiers and redirects, then prevention, active player first | 11,196 boards through both public actions and standalone helpers, 32,352 reply sequences |
| [Fight](Sorcery/Fight.lean) | First strike and Lance, splitting damage, Lethal, Ward, healing, Critical Strike, Gift of the Raven, leaving a fight, attacked sites | 85,440 fights, 9,055,827 reply sequences |
| [DeathReplacement](Sorcery/DeathReplacement.lean) | Ward, Aegis, Lady Iseult, a minion's own lives, sacrifice | 6,912 simultaneous deaths |
| [Movement](Sorcery/Movement.lean) | Steps in all four regions with Airborne, Burrowing, Submerge, Voidwalk and Movement +X | 5,312 units, 424,960 destinations |
| [Cost](Sorcery/Cost.lean) | Additional costs, then increases, then reductions, and affinity | 1,704 boards, 7,824 prices |
| [Projectile](Sorcery/Projectile.lean) | Flight through one region, first unit hit, ties, volleys, Ranged | 83,808 shots |
| [Attachment](Sorcery/Attachment.lean) | Picking up, dropping, moving while carrying, leaving the realm | 11,508 sequences of three turns |
| [EntryWindow](Sorcery/EntryWindow.lean) | Order of Genesis abilities and sites when minions enter together | 140 groups, 1,965 orders of events |
| [SummonEntries](Sorcery/SummonEntries.lean) | Entry one minion at a time when no triggers compete, with child choices, departures and the end of the game | 266 queues |
| [DodgeRoll](Sorcery/DodgeRoll.lean) | Where the spell is during Vaults of Zul and Chains of Prometheus | 30 boards, 772 reply sequences |

Each proof holds under the assumptions of its model. The Rust comparisons
cover the listed boards only. The [damage harness](../tests/lean/damage.rs)
runs each board twice, giving 22,392 comparisons. It sets both current and
maximum Avatar life to 100 to measure damage without an early loss. This
fixture does not test a legal starting life total or death blows.

See [verification limits](limits.md).

### Ordering choices

The entry comparison checks every order, including simultaneous Genesis
abilities when no site reacts.

No published rule orders competing death replacements. The model proves that
the engine's order (Aegis, Lady Iseult, the minion's own lives) gives one of the
possible results. The comparison checks that exact order.

### Outside the models

- The text of individual cards, except where a card supplies one of the effects
  above. [Card evidence](#card-evidence) covers those with Rust scenarios.
- Strikes by a defending site, units larger than one square and connected edges
  (except in Reachability).
  [Rust scenarios](../tests/site_combat.rs) cover Free City.
- When in a turn a unit may pick up or drop. The carrying comparison uses one
  operation a turn.
- Damage from effects outside the [damage harness](../tests/lean/damage.rs).
  It compares a declared attack or spell with the corresponding standalone
  strike or damage call, including choices about the same hit.
- [World](Sorcery/World.lean), [Effects](Sorcery/Effects.lean) and
  [RandomTape](Sorcery/RandomTape.lean) describe how the engine stores and
  replays a game. They have proofs but no generated boards. Rust tests
  exercise the code they describe.

## Lean models

- [TriggerOrder](Sorcery/TriggerOrder.lean) proves choice membership and progress,
  inventory conservation, forced-completion correctness and idempotence, and
  that repeated pops emit the declarations in order and preserve the remaining
  queue. With distinct declared occurrence IDs, the drain emits no repeats.
- [DeathWave](Sorcery/DeathWave.lean) models two declaration queues. The non-active
  player declares first when both need input. Offered IDs coincide with accepted
  choices. Resolution waits for all declarations and checks the nonactive queue
  first.
- [DeathFlow](Sorcery/DeathFlow.lean) models the wave stack, pending scans, and a
  consumable continuation. A child prompt blocks its parent. Resumption requires
  a completed scan and an empty stack, and consumes the installed continuation.

- [Attachment](Sorcery/Attachment.lean) bounds parent traversal using a
  topological rank. With a fixed set of movers and a shared destination
  function, simultaneous displacement preserves retained edges' co-location
  and rank, and keeps nonmoving units in place. A batch pickup preserves
  acyclicity when the selected riders exclude the carrier and its ancestors.
  `cargo_stays_with_its_carrier` covers every operation in the comparison.

- [World](Sorcery/World.lean) models the shared entity ID cursor. For
  swap-removal of a row before the last, it proves that the removed ID no
  longer resolves, other rows remain members, and the cursor is unchanged.

- [RandomTape](Sorcery/RandomTape.lean) proves that a successful read consumes
  the head and preserves the tail. Verify mode requires the exact seeded draw,
  and either mode refuses an exhausted tape or a mismatched starting seed.
  Rust replay tests cover both modes through a nested Deathrite choice.

- [DeclaredDraw](Sorcery/DeclaredDraw.lean) proves that taking a card spends
  one unit of the declared budget, a pending child blocks another draw, and
  returning from the child preserves the budget and consumes the return.
  For an ordered batch, the suspended caller passes to the next draw. Only
  the final unblocked, fully spent draw can resume it, once. Game end cancels
  the caller. The model starts after order selection. The Rust regression
  `avalanche_waits_for_both_vault_draws_in_either_order` checks the preceding
  order prompt, both orderings, rejected input, and deck-out on the second draw.
  [DeclaredDrawTrace](traces/DeclaredDrawTrace.lean) generates the legal pile choices
  and completion events for all 64 six-card pile sequences. The Vaults test
  compares each step in both player orders, with and without exhaustion at
  each draw (896 traces). Lean also checks the same parent trace with a
  blocking child on every successful draw. Returning the child preserves the
  result of the original draw. Rust runs both variants (1,792 traces), using
  two Chains of Prometheus triggers per successful interrupted draw. The Rust
  assertions check the tied candidates, active chooser, stale and wrong-player
  replies, cards in hand, avatar positions and game result. Lean abstracts
  the tap choices into a single blocking child.

- [Effects](Sorcery/Effects.lean) models one instruction application and its
  settlement child. A waiting program cannot apply another instruction.
  A successful child return can be consumed once and lets the program apply
  the next instruction. A terminal child discards the program. An accepted
  choice binds its value at the saved cursor and consumes the prompt.
  Wrong-player input cannot bind a choice. The model abstracts effect
  operations. Rust fixtures cover damage, search, and shuffle semantics.

- [Projectile](Sorcery/Projectile.lean) proves that spent and remaining
  shots conserve the initial budget through any modeled prefix. A pending
  child blocks another shot and completion. Its return leaves the counts
  unchanged, and completion requires zero remaining shots. A second part
  proves that a flight stays in its region and that only the nearest legal
  units can be hit.

- [DodgeRoll](Sorcery/DodgeRoll.lean) models one paid spell and its move.
  Movement settlement, Vaults, and Chains keep it in escrow. The Vaults return consumes the
  move and can only occur after Chains returns. A transfer budget bounds
  cemetery writes to one across every modeled prefix.

- [SummonEntries](Sorcery/SummonEntries.lean) models entry when no triggers
  compete for an order (see EntryWindow above). It takes a queue of already placed
  entrants and abstracts each suspended subresolution as a child. A pending
  Genesis child holds the current arrival, and a pending arrival child holds
  the next Genesis. A mismatched child return makes no progress. The model
  proves callback order and at-most-once execution for distinct entrant IDs
  over every modeled prefix. An absent or relocated entrant skips its callback.
  Ending the game cancels the remaining entries and makes later inputs inert.
  Rust regressions exercise the concrete Boneyard and Border Militia hooks.

- [Observation](Sorcery/Observation.lean) proves that anonymous hand-back
  counts remain lower bounds through every modeled history. Keeping the
  public view and the drawn back fixed preserves the public observation
  after a Collection transfer, even if the transferred card name changes.
  Likewise, two one-card departures with the same public set of possible
  backs preserve equality of the public view. A player outside the
  Collection choice receives an empty draw domain.

## Differential traces

[Trace.lean](traces/Trace.lean) and the [Rust queue adapter](../tests/lean/triggers.rs) compare single-queue operations
and final queues. For example, `012/21fnnnn` declares 2 then 1, automatically
appends 0, drains the queue and checks the empty result. The corpus covers five
initial queues, all sequences of up to four operations, and that longer example.

[DeathTrace.lean](traces/DeathTrace.lean) and the [Rust adapter](../tests/lean/deaths.rs)
run death waves. With replay tracing enabled, a repeated run checks refusal
strings, exact ordered offers, events, and snapshots at each boundary. The
Lean comparison checks accepted and
refused responses, the IDs offered to each player, and ordered Deathrite and
avatar-movement events. A simultaneous setup such as
`022/1301` gives each player two triggers with player 0 active, then attempts
`13` and `01`. Each response encodes the player followed by the occurrence ID.
The `n0` and `n1` setups test a child wave interrupting its parent. The `w` setup
tests Wave of Eviction pausing three times and progressing by one square after
each resumption. Prompt IDs are sorted because response legality depends on
membership. Event order is preserved. In the Wave of Eviction fixture,
identical Root Spider Deathrites are recorded as counts at each step.

[CollectionTrace.lean](traces/CollectionTrace.lean) and the
[Rust adapter](../tests/lean/collection.rs)
compare Curiosa draws and a possible face-up or concealed site play. They
check public counts and the chooser's ordered, deduplicated Collection
offers. The Rust adapter checks that the other player receives no
Collection choice and no revealed name. Inputs such as `vwt/t` draw a
Valley, Toolbox and Icicle Dome from a reserve set up in reverse order,
then play the trap. The five card keys
include two Spell identities and a synthetic Avatar in the reserve to
exercise all three backs.

Run all three comparisons from the repository root.

```sh
cargo test --locked --features ecs-replay --test lean trigger_order death_waves collection_observation
```

The comparisons exercise bounded traces through the production Rust engine.
The proofs apply to the abstract models. Eventual resumption for arbitrary card
hooks remains open. It requires assumptions about finite trigger generation,
answered prompts, continued execution, and absence of cancellation or a
terminal game.

## First-turn and draw decisions

[Start](Sorcery/Start.lean) covers an ordinary Avatar with a playable home
site, cards remaining in both piles and no interrupt. The theorems check
the offered set against the model transition, exclude a second normal
draw, preserve both piles on opening and conserve hand plus pile counts
on a draw. [The rule source](../spec/authorities.md#open) is RB26.10 p. 16.

[StartTrace.lean](traces/StartTrace.lean) generates twelve replies across the two windows.
The Rust fixture repeats the matrix for both starting seats and checks
serialized state equality for every refusal. The model excludes card
overrides, empty piles, triggered draws and later Main Phase behaviour.

## Spellbook reveals

[Reveal](Sorcery/Reveal.lean) models [two triggered abilities](../spec/effects.md#revealing-and-summoning-the-top-spell)
with an available surface location, a live source and no entry replacements.
For any list length, the final spellbook plus any placed card is a permutation
of the original spellbook. This preserves duplicate counts. The model also
proves decline leaves the book unchanged, a non-minion goes to the bottom for
Lilith, and successful summons preserve ownership and set the controller.

[RevealTrace](traces/RevealTrace.lean) generates [186 rows](fixtures/reveal.txt) from every
ordered book of zero to three cards over one representative minion, magic and
artifact. Each row specifies ability, source seat, initial book, optional reply,
reveal, final book and placement. The leftmost character denotes the top.
A placement encodes card, owner and controller. A dash means no value.
The Rust comparison reverses the input for storage and drives actual turn
transitions and replies. It checks the other spellbook remains unchanged.

The model excludes interrupted arrivals, illegal destinations, source changes,
private observation and interactions with other triggers. The finite comparisons
do not establish Rust equivalence outside the tested cases.

## Two-step spell targeting

[Reachability](Sorcery/Reachability.lean) characterises a legal path by its endpoints and an optional
intermediate square in the same region. It proves symmetry and monotonicity under
region expansion. [ReachabilityTrace.lean](traces/ReachabilityTrace.lean) enumerates 1,536 boards across all 20
origins, planar and connected edges, every subset of blocked orthogonal neighbours,
and three patterns for the remaining terrain (all open, even or odd squares open).
Lean checks that clearing distant squares from the region preserves each result,
so the Rust fixture can place mana sites outside casting range.

Each case runs in all four regions with a Sorcerer granted the relevant traversal
keyword. Surface and void use Spires and empty squares. Underground and underwater
use Spires and Aqueducts. The Rust test checks exact and duplicate-free
Disenchant offers, then submits every square on a separate branch and checks
acceptance and hand consumption (122,880 attempts).
The Rust assertions additionally check removal of a borrowed Bull Whip, survival
of an artifact at another depth, overlap with a four-square Crusade, and exact
cemetery contents for both players. Lean supplies the legal squares. The removal
expectations are independent Rust assertions. The fixtures do not check whether
the positions can arise through legal movement or changes of region.

## Mulligan order

[Mulligan](Sorcery/Mulligan.lean) proves that exchanging cards preserves pile length, that
draws followed by the remaining pile reproduce the original pile followed by
the declared returns, and that sufficient fresh cards exclude returned copies
from the draw. These proofs apply to the Lean pile operation.

The differential check supplies distinct card identities in fixed hands of
six (Sorcerer) and seven (Magician). It compares hand order and both piles
top first after keeping or returning every ordered selection of one to three
cards. Each available pile starts with zero to three cards. The 3,552 cases
stop before the other player commits, isolating replacement from turn start.

For each case the Rust harness also rotates hidden cards within each hand
back type and reverses the piles. Before the reply, after replacement and
after the other seat keeps, it checks that the opponent has identical legal
actions, public observations and bot observations. Both projections must
still show the owner their exact hand. These paired checks cover the selected
permutations with the Sorcerer going first. Shuffling, arbitrary compositions
and later reveals are outside this comparison.

## Shuffle

[Shuffle.preserves](Sorcery/Shuffle.lean) proves the model preserves the multiset of cards
for every list of swap choices, including repeated card identities. The trace
uses integer scaling for the 32-bit samples. Its final sample maps a value
of zero to zero and each positive value to its predecessor, modelling the
engine's outgoing seed. Each of seven seeds drives a chain of 21 piles with
sizes 0 through 16, then 30, 60, 90 and 101. The check compares every card
position and outgoing seed with Rust. It does not prove statistical uniformity
or equivalence for all seeds.

## Game properties

[The property tests](../tests/properties/main.rs) run without Lean. A normal
`cargo test --locked --test properties` generates 8,000 cases for each of 16 properties,
then also checks specific regression boards. Individual properties have
preconditions, so a generated case can be inapplicable. Set
`PROPTEST_RNG_SEED=20261230` to reproduce a run. The mirror comparison
rotates both players' boards, including oversized units and their cargo.
It matches random outcomes by the object, location or card they represent.
The storage check reorders units and artifacts while preserving their IDs
and verifies that the same draw still selects the same object.

The strike property compares corresponding damage decisions inside and
outside combat. It models extra strikes and forced turn endings. Focused
boards check retaliation separately. See [standalone damage and strikes](../docs/integration.md#standalone-damage-and-strikes)
for the reply protocol.

Run `cargo test --locked --test properties every_layer_dependency` to
exercise the combinations in [the layer report](fixtures/layer-order.txt) without
waiting for the random generator to pick them.

To add a property, write a function of a random game in
[rules.rs](../tests/properties/rules.rs) and list it in `main.rs`.
To report all violations found in a minute, run the command below. Omit
`WITH` to remove the requirement that every game includes the named cards.

```sh
SURVEY=60 WITH="Cage of Sidrak + Infusion Factory" cargo test --locked --release --test properties storage -- --nocapture
```

## Card evidence

Run `python3 verification/evidence.py` from the checkout root to validate
the [clause index](../spec/clauses.tsv) against the compiled catalogue,
source file digests and [scenario identifiers](../spec/cases.tsv).
The checker also compares the public action list with
[the action inventory](../spec/actions.tsv). It flags catalogue names in
decision types, numeric ability identifiers and known ways of encoding
non-spatial choices as printed targets. Review any matches with game
terms shared by a card name in [decisions.py](evidence/decisions.py).

For inline programs the checker requires a nonempty operation list on the
named card and hook, with no competing native registry hook. Static programs
must have a nonzero mana or power modifier.
Use `python3 verification/evidence.py --run --require-engine` to execute the
Rust suite with replay enabled, require passing results for every registered
scenario and check the [Codex block review](../spec/codex.md).
This also compares the private typed cast table against the index in both
directions, including program IDs and replay handler labels. These checks
establish registration. They cannot prove operand values or rule semantics.

A source digest covers the entire file. When a source changes, review every
clause that names that path. Check each handler and its scenarios before
updating `source_sha256` for those rows in [clauses.tsv](../spec/clauses.tsv).
For example, `shasum -a 256 src/movement.rs` prints the digest for that file.
Run the check above to catch stale hashes and missing handlers or scenarios.

The four Inert entries are deck construction exceptions. External CLI cases
remain visible in their own column and are excluded from the standalone pass.
Ruling IDs point to catalogue evidence. Only [reviewed official provisions](../spec/authorities.md)
carry an official source claim. A handler name and a passing scenario do not
prove that all paths through the handler implement the rule.
