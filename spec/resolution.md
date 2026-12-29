# Deterministic driver

[Specification index](README.md) · [Action payloads](../src/actions/types.rs) · [Routing](actions.tsv)

## API and error behavior

Applicable provisions include [SET](authorities.md#set), [ACT](authorities.md#act).

Keep expand_actions_into_with clearing the caller's output and apply_action_with
returning Result<(), &'static str>. Preserve trace-enabled and trace-disabled
semantics. Add these internal interfaces, generic over ScriptRegistry.

~~~rust
enum Boundary { Main(Player), Waiting(DecisionId, Player), Over }
enum Failure { Refused(&'static str), Fault(Fault) }
struct Input { decision: DecisionId, player: Player, action: Action }
fn offers(view: View<'_>, player: Player, out: &mut Vec<Action>)
fn validate(view: View<'_>, input: Input) -> Result<Intent, Failure>
fn advance(state: &mut GameState, input: Input, sink: &mut impl EventSink)
    -> Result<Boundary, Failure>
~~~

The [stale decision example](../examples/stale_decision.rs) assigns a match-local
revision to each boundary. Every accepted action invalidates outstanding
replies from both seats. Refresh the other seat's offers after an independent
opening choice. Use a fresh session identity when restoring or branching a
game. Authenticate the seat separately and keep raw offers server-side.
The revision check assumes serialized access to one authoritative game. The public Rust apply function takes a player and action without
a client decision ID. It cannot distinguish a stale submission from an identical
currently legal action. Validate terminal status, decision, player, variant,
indices, source eligibility, targets, costs and permissions in that order for
new routes. Preserve existing error strings through a per-route mapping.
Refusal changes no state, trace, seed or counter. Operation-specific failures
after payment are resolution outcomes. Never return an illegal-action error
after committing a cost.

### Opening input encoding

Only seats 0 and 1 can submit actions. Other byte values yield no offers
and a refusal, including through replay. Use `KeepHand` for no returns.
A `Mulligan` selects one to three distinct hand indices in order. Unused
slots are zero, matching the ordered offers. Both actions consume the
seat's opening choice on success. These encoding constraints are local to
the Rust API. See [opening submission tests](../tests/legal_actions.rs).

Faults include invalid programs, unavailable capacity, overflow outside declared
arithmetic, invalid frame transitions, broken invariants and exhausted test
fuel. Reject before commit where possible. A fault after a commit invalidates
the branch. Stop the run, report a reproducible snapshot and discard the branch.
Never count a fault as a loss or retry on a partially mutated world. Test runs use a configurable step limit per root
action and retain the last 64 transition records on failure.

## State and ownership

Applicable provisions include [ZONE](authorities.md#zone), [OWN](authorities.md#own).

Driver holds stack Vec<Frame> bottom to top, decision Option<Decision>, next
IDs and revision. A Frame holds id, parent Option<FrameId>, source snapshot,
payload, stage, cursor u32, pending_scan bool and optional child return slot.
A Decision holds id, owning frame or root, player, family, revision and typed
choice domain. Generate ordered actions lazily from that domain. No pointers
into state, function closures, random sampling or writes during enumeration.
The top frame alone may expose a prompt. A waiting parent stores a return
stage, never a second live decision.

| Frame payload | State moved into the frame | Resume rule |
|---|---|---|
| Program | ProgramId, EffectCtx extended with typed targets, instruction index, operand bindings | Advance past committed instruction before child work. |
| Death | settlement flag, ordered wave stack, pending scan and finish_site_play | Execute the algorithm below. Caller holds the continuation. |
| Start, End | start_triggers, end_triggers and pending discards | Start uses active queue. End follows [QUEUE](authorities.md#queue) for declaration and resolution. Check deaths between resolved triggers. |
| Draw, Declared, Vault | draw_flow, declared_draw, declared_draw_queue, vault_order, drawn_this_turn | Order mixed triggers before resolving a tie. Preserve FIFO deferred draws, selected deck counts, replacement choices and completion. Resume at next unconsumed draw. |
| Search, Access, Pact | pending_search, cemetery_prompt, collection_prompt, pact | Keep costs and follow-up choices across a sacrifice or reveal. Each affected unit retains its own destruction or sacrifice request until death settlement. |
| Random | random_prompt, candidate order, sampled outcomes and continuation | Resolve one outcome and consume the prompt without rerolling. |
| Site, Summon, Flood | site_follow_up, summon_sites, flood_choice, entry_order | Assign passive timestamps before collecting Genesis. Preserve selected squares, remaining work and one-shot finalizer. |
| Walk, MoveAttack, Wave, Blink | movement path, pending attack, after-push state, blink | Resume at next step after settlement. Recheck moving source existence. |
| Battle, Projectile | battle, pending Dodge Roll and pre-defense responses, projectile, defender order, strike groups, direction, hit cursor | Resume the exact choice or next strike, preserving allocated damage. |

Use existing module payload types initially. Map AfterTurn and AdvanceTurn to
distinct return stages. Keep movement, damage and settlement contexts separate
even if all refer to the same entity. Derive the active decision from GameState::action_player and the actual response dispatch.
Disagreement between owner, offers and acceptance blocks that route.

The [combat contract](combat.md) defines the individual movement, response,
draw and damage boundaries for the Battle and Projectile frames.

## Small steps

Applicable provisions include [QUEUE](authorities.md#queue), [DEATH](authorities.md#death), [END](authorities.md#end).

1. At an input boundary validate without mutation. Consume the decision only
   on success. A root action installs its owning frame. A response writes the
   selected binding into the waiting top frame and changes it to Ready.
2. Ready prepares one of Commit, Call, Ask, Return, Cancel or FinishGame.
   Commit validates a plan, applies one atomic group, records its events and
   advances to its recorded next stage. A group may include a marker for a
   subsequent state-based check. Event recording never dispatches callbacks.
3. Call saves the parent's next stage and fresh child ID, marks it Blocked,
   then pushes exactly one child. Calls are depth-first. Sibling work is held
   in an ordered queue in the parent. Replacement effects run before the
   affected write. An interrupt suspends the operation at its named window.
   Revalidate live targets on return to an uncommitted write.
4. Ask either performs the rule's explicit empty or singleton branch or
   publishes a fresh decision and returns Waiting. A mandatory prompt with
   zero legal choices and no explicit fallback is a fault. Optional decline
   is an explicit action. Never auto-select merely because only one action
   exists unless the rule authorizes it.
5. Return verifies parent and child IDs, pops the child, takes the return
   slot once, writes its result and unblocks the parent. Cancel follows the
   same path with a cancellation result. Retain paid costs unless the program
   explicitly compensates. Cancel outstanding descendants deepest first.
   A completed root returns to the current phase's next decision.
6. FinishGame supersedes further calls. Preserve winner, deck-out and phase.
   Run required cleanup once, including pending site finalization when owed,
   clear pending draws and projectiles, invalidate decisions and drop all
   remaining frames without resuming gameplay. Over exposes no actions.

Settlement windows belong to the originating rule. Preserve the legacy call
site until the relevant gap has a ruling fixture. A movement step, completed
trigger and simultaneous damage batch are distinct windows. Never insert a
death scan between contributions in one simultaneous group.

### Death algorithm

The reference is [death.rs](../src/resolution/death.rs).
Mark with the current survival, replacement and retry checks. A wave stores
two queues of (TriggerId, Unit snapshot). For each queue, automatically append
a sole remaining item. Ask nonactive then active for queues with multiple
remaining items. A choice removes the first matching occurrence and appends
it to declared. Finish both declarations before firing. Pop nonactive FIFO
then active FIFO. Check live ID, then use the snapshot for source, controller,
silence and disable behavior. Skip absent sources. Consume the occurrence
before calling its effect.

Set pending_scan before yielding to a child effect. On return clear the flag
and scan once before the next parent trigger. Push a discovered wave above
its parent. Empty waves pop. After the last wave, remove marked units using
the lifecycle contract and reset retry flags. Repeat scans until unchanged,
including the changed-without-triggers case. Consume the caller continuation
once, then honor owed site finalization at the corresponding legacy boundary.
No child may recursively create a second independent outer death settlement.

**Witness.** With active player 0 and queues [A,B] and [C,D], declarations
B and D force A and C. Fire D. If D creates a child pair E,F, resolve that
pair in its declared order before C,B,A. A wrong-player choice during the
child leaves the entire stack unchanged. If the game ends during E, do not
fire F,C,B,A. Test with live sources and with B removed before its turn.

### Randomness and disclosure

Use GameState::next_rand with its existing wrapping u32 arithmetic. Preserve
ordered candidates and multiplicity. For random::determine use the high 32
bits of u64(sample) times candidate count. Empty candidates consume no RNG.
Apply controller overrides before sampling. Otherwise take 1 + extra_rolls
samples and deduplicate offered outcomes in first-seen order. Follow the
existing forced-outcome rule. Keep Jester's choice of discard kind distinct
from revealing a hand index. Record raw values and seeds privately. Replay
recomputes and asserts them. Other legacy random paths keep their exact
sampling algorithms until a separately tested conversion.

Construct Observation(player) from an allowlist. Include public realm and
turn facts, permitted card identities, own visible zones, opponent public
counts, remembered reveals and that player's visible options. Exclude the
seed, hidden order, opponent private cards, disguised identities, private
bindings and trace-only identifiers. Track knowledge by occurrence and viewer.
Remove positional knowledge when a shuffle obscures it. Keep a separate
privileged simulation API. Never give its state to an information-safe policy.
