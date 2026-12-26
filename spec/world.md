# World and transaction contract

[Specification index](README.md) · [Current storage](../src/state.rs)

## Identity and bounds

Applicable provisions include [MAP](authorities.md#map).

Use private-field transparent Rust newtypes with Copy, Eq, Hash and Debug.
Expose TryFrom for untrusted primitives. Do not expose unchecked constructors
outside the owning module. Use Player(u8) in 0..2, Square(u8) in 0..20,
Mask(u32) with bits 20..31 clear, EntityId(u16) in 1..=65535 and the existing
CardId(u16) validated against the loaded catalog. Location is (Square, Region)
with Surface, Underground, Underwater or Void. Use existing grid conversions
and edge connectivity. A valid square alone does not authorize entry.

UnitId, ArtifactId and AuraId wrap EntityId. Share one increasing allocator
across these three kinds. Store next as Option<NonZeroU16> internally after
facade migration. Before that use 0 only as the exhausted next_id sentinel.
Reserve the entire batch with widened arithmetic. Failure consumes no IDs.
Create a fresh ID for each new incarnation. Control changes, moves and in-place
transformations retain the ID. Distinguish SiteRef { square: Square, epoch: u32 }
from a bare Square. Increment a per-square epoch on replacement or removal,
including same-card replacements, independently of effect timestamps.
FrameId, TriggerId, DecisionId and Revision are separate checked u64 counters
local to a branch. Preserve counters in clones, never address another branch
by ID alone. Reject exhausted counters as engine faults.

An action referencing a hand index, unit bitset or artifact mask refers to the
ordering at its decision. Validate bounds and unused bits before indexing,
then convert to occurrence handles or a frozen zone selection before mutating.
Consume multiple zone indices in descending index order while retaining the
declared effect order separately. For identical cards keep occurrence identity
in the trace adapter. A zone entry retained across a yield requires an
occurrence token that follows the entry through moves, or an unchanged zone
revision plus index. Invalidate and re-evaluate stale selections according to
the owning rule. Never silently select the new occupant.

## Component schema

Applicable provisions include [ZONE](authorities.md#zone), [OWN](authorities.md#own).

These are the required
logical groupings. Braces in the field column group fields of the same type.
Every live row has exactly one of each component listed for its kind.

| Kind and component | Fields and types | Exclusive mutation boundary |
|---|---|---|
| Unit, artifact identity | id EntityId, card CardId, owner and controller Player | lifecycle, with control change through explicit transfer |
| Unit, artifact body | sq Square, region Region, carried_by Option<UnitId>, tapped bool | relocation and attachment own position and edges, status owns tap |
| Unit vitality | damage and life i16, deaths_door bool, door_turn u16, lives_spent u8, turtle_prevented_turn Option<u16> | damage and prevention |
| Unit status | is_avatar bool, entered_turn u16, turn_actions u8, skip_untap, stealth, ward, silenced, disabled, court_disabled, location_disabled, burrowed_safely bool | lifecycle sets role and entry, turn system resets, status recomputes derived flags |
| Unit modifiers | power_mod and temp_power i8, extra_keywords and temp_keywords Keywords | modifier system |
| Unit mortality | death_request Option<DeathRequest>, marked_for_death and defer_death_retry bool | death settlement |
| Artifact orientation | facing u8 | artifact ability validates direction |
| Aura | id AuraId, card CardId, controller Player, sq_mask Mask, entered_turn u16, entered_at u32 | lifecycle and footprint change |
| Site identity | sq Square, card CardId, face_down and copy_card Option<CardId>, owner and controller Player, entered_at u32, is_rubble bool | site lifecycle, reveal and copy |
| Site overlays | flooded_at and temporary_flood_at Option<u32>, standing_wave_at [Option<NonZeroU32>;2], temporary_affinity Thresholds | terrain and expiry |
| Site flags | vault_claimed, floodplain_used, tapped, silenced, ward bool | site ability and status |
| Player | avatar_unit_id UnitId, mana_spent and mana_gained u16, kept_hand bool, ordered card zones | setup, payment, zone transfer |

Resource storage follows GameState. Keep [Option<Site>;20], StackVec<Unit,40>,
StackVec<Artifact,16>, StackVec<Aura,8> and [PlayerState;2]. Hand, collection
and banished use Vec<CardId>. Spellbook, atlas, and cemetery use SmallVec
with 64, 36, and 64 inline slots respectively. A legal game can move more
than 64 cards to a cemetery, so cemetery indices use usize and the array
in existing archives keeps its ordered numeric representation. Capacity
exhaustion in fixed storage is an engine fault unless a separately specified
rule prevents admission. Do not treat it as a loss.

Keep format GameFormat, seed u32, turn u16, phase Phase, active_player and
first_player Player, winner Option<Player>, decked_out bool and skipped_turns
[u8;2] under match administration. Keep next_effect_timestamp u32 checked,
realm_flooded_at Option<u32> and magellan_wrap bool under terrain. Keep
persecutor_used bool, persecutor_brand Option<UnitId>,
harbinger_squares [Mask;2], harbinger_used_turn [Option<u16>;2], witch_curses
Curses, court_disables StackVec<CourtDisable,4> and pith_spells Vec<StolenSpell>
as explicit rule resources until their systems migrate. Resolve temporary
sacrifice references into the owning frame. All remaining pending fields move
to the [driver](resolution.md). Clone and clone_from must overwrite every
semantic field, including previously nonempty optional resources.

## Internal interfaces

~~~rust
fn unit(&self, id: UnitId) -> Option<&Unit>
fn units_at(&self, loc: Loc) -> impl Iterator<Item = &Unit>
fn riders(&self, carrier: UnitId) -> impl Iterator<Item = &Unit>
fn carried_artifacts(&self, carrier: UnitId) -> impl Iterator<Item = &Artifact>
fn plan_move(view: View<'_>, id: UnitId, to: Loc, own_step: bool)
    -> Result<MovePlan, Fault>
fn commit(world: &mut GameState, plan: Plan, sink: &mut impl EventSink)
    -> Result<(), Fault>
fn validate_world(view: View<'_>) -> Result<(), InvariantError>
~~~

View borrows a single immutable state. Queries preserve row order, include
marked units until removed, and never implicitly filter by team or targeting
rules. Predicates specify exclusions. Start with scans. Version any later
cache by Revision, rebuild before use after writes and compare with direct
queries in tests. No cache or address participates in equality.

A Plan owns its expected revision, typed commands, ordered facts and next
frame transition. Build it privately and consume it without yielding or
crossing branches. Validate every handle, bound, arithmetic operation and
capacity against the projected sequence before writes. Reserve fallible
resources up front. Apply writes in order without callbacks, refresh derived
fields, increment revision once and publish buffered facts. No observer can
see a partially applied group. A stale internal plan is a fault. Never retry
it against a different decision. Single-command plans need no heap allocation.

Every animated artifact reserves one artifact row until it returns or leaves play.
Ordinary artifacts plus animated forms must fit in the 16-row store. A change
of form reuses the same slot. When restoring the archive, leave a missing card
in its current zone if there is no slot for it. Validate the combined occupancy
after resolution.

## Lifecycle and relocation algorithms

Applicable provisions include [TRAVEL](authorities.md#travel), [DEATH](authorities.md#death), [FORM](authorities.md#form).

1. Admit only a validated definition, permitted kind, legal destination and
   complete components. Spawn by appending in declared order. Record entry
   facts before dispatching Genesis. A token does not consume a deck copy.
   A paid cast prepares its row and occurrence ID before taking its card or
   charging mana. A batch reserves its ID range and validates every carrier
   against the live rows and that range before appending. A carrier chain
   that reaches a live row leaves the batch, since a validated live row
   cannot refer to a prospective ID.
2. For attach, require live distinct endpoints, compatible location and
   rule-specific carrying permission. Walk the prospective parent's chain,
   rejecting the child or any repeated ID. One parent per rider. Dropping
   clears the edge and keeps the last carrier location unless the rule moves it.
3. For a stationary relocation leave every field unchanged. Otherwise detach
   the moving root. Use a LIFO work list seeded with the root. For each mover
   clear burrowed_safely, set destination, update carried artifacts, then scan
   riders in row order. Detach a rider at its original location if an active
   three-power entry ban applies across squares, the rider cannot physically
   traverse the crossed border, or a forced move changes its region. Leave its
   subtree there. Push other riders in scan order. Evaluate
   predicates against the intermediate facts in scan order using
   a private overlay when entry checks depend on those facts. With a validated
   co-located graph and no cross-square rider entry check, stage the affected
   slots directly. Refresh location disables after the whole relocation.
   Path triggers and settlement belong to the caller between steps.
   For simultaneous displacement, freeze movement membership and each
   destination against the original rows. A rider edge survives when both
   ends move or both stay. Commit row edits together and return the movers
   in original row order for movement hooks.
4. On unit removal preserve swap_remove. Removing A from [A,B,C] results in
   [C,B]. Return stolen spells to their owners in the current Pith removal
   order. Detach direct riders and drop artifacts at the removed location.
   Refresh dependent disables. Keep trigger snapshots separate from live
   rows. Route physical cards once to the rule's destination. For sites use
   copy_card, then face_down, then card to recover physical identity.
5. Check unique IDs, valid references, bounds, acyclic attachment, co-location,
   square/index agreement, valid active avatars in playable states and pending
   decision ownership after commits in debug runs. Reconcile physical cards
   across zones, board, escrow, stolen cards and pending transfers with a
   test ledger. Exclude generated tokens and virtual copies. Account explicitly
   for setup imports, collection movement and removals. A conservation claim
   requires this ledger and a definition of the starting population.
