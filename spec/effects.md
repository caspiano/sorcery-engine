# Card programs and system contracts

[Specification index](README.md) · [Operand and opcode declarations](../src/effects.rs)

## Compiler and routing

The catalogue and hook programs are checked-in generated tables. The upstream compiler runs separately.
Emit a static table indexed by CardId, then by hook and clause
ordinal. Use the catalog hash plus card name, hook and ordinal as the external
key. Never retain dense IDs across changed catalogs without remapping.
Use Cast, Genesis, Deathrite, Start, End, ArtifactEnd, Activate(index),
Ability(index), Trap, SiteMovement and Static hooks. Preserve separate
static_extra_mana u8, aura_extra_mana u8 and static_power i8 inputs.

Every clause has one dispatch route. Program runs typed code. Native invokes a
named system with the same transition contract. Inert requires reviewed evidence
of no behavior at that hook. Unresolved records a gap ID and blocks enablement
of that clause. Multiple ordered clauses are allowed only with explicit
composition. A native and generated implementation of the same clause must
never both fire. Capture current dispatch precedence for each hook. For
example fire_on_cast handles Common Sense, cemetery routing and special casts
before the registry, then uses generated ops as fallback. Registry presence
alone does not establish which path runs.

## Instruction language

Use static slices and checked indices. ProgramId is u32, binding slots are u8,
program counters are u32. A program contains a hook, target spec, immutable
instruction slice, operand types and declared read/write sets. All branches
are forward. Repetition over a bounded count or frozen list is an explicit
frame with a decreasing cursor budget. Calls to triggered effects use the
driver stack. No unrestricted jumps, recursion in expressions or arbitrary
callbacks in verified programs.

~~~text
Instruction = Bind(slot, selector, timing)
            | Test(predicate, false_pc)
            | Decide(domain, slot, empty_pc, singleton_policy)
            | Apply(op, missing_policy, window)
            | Batch(nonempty_contributions, window)
            | ForEach(frozen_slot, item_slot, body)
            | Return | Cancel(reason)
timing      = AtDeclaration | AtInstruction
predicate   = Exists(slot) | HasKeyword(unit, flag) | ControlledBy(unit, player)
            | InRegion(entity, region) | Not(predicate) | All(predicates)
missing     = SkipOperand | CancelClause | UseSourceSquare
window      = AfterGroup | AfterInstruction | CallerSettles
~~~

Bind captures IDs in canonical order. Declaration bindings are a contiguous
prefix evaluated before payment. A live lookup reads the current row by ID.
Snapshots are explicitly typed SourceSnapshot or LastKnown and cannot be
write destinations. Test evaluates once against the current view. Decide
uses a family from actions.tsv and a typed outcome list. Empty domains jump
to empty_pc. Forced singleton binds immediately, Interactive always asks.
Repeated instructions cannot repeat a paid cost. ForEach freezes membership
once and rechecks liveness per item. Its body cannot modify the frozen list.
AfterGroup settles once after the batch, AfterInstruction after one operation,
CallerSettles delegates to a specified parent stage. Return ends the clause.
Cancel skips remaining operations and reports a reason to its caller.

Use the current TargetSpec variants for declaration predicates. Preserve
eligibility, ward, region, range, protection and optional square logic in
actions.rs. Keep spell-specific selectors as named queries. Distinguish
legal enumeration from a bot shortlist. For example, an artifact selector
that only emits the first artifact needs an independent completeness check.
Do not claim completeness by comparing two uses of the same enumerator.

OpTarget resolves ChosenUnit from a validated binding, SelfUnit from the
source ID, avatars by controller, and All groups by the existing collect_targets
filters in row order. At-square groups use the selected square or the source
when explicitly permitted. OpLoc uses SourceSq, ChosenSq, TargetUnitSq,
OwnAvatarSq or RandomEnemySite. UseSourceSquare is legal only for a location
operand with an approved fallback. Random selection goes through the driver.
Who uses Controller, Opponent or Both. Preserve per-op player order, including
0 then 1 for both-player deck draws. EndOfTurn expires at the cleanup
stage. Permanent persists on the incarnation until removed or explicitly reset.

Validate every reachable instruction, slot type and initialization on all
incoming paths, hook context, keyword mask, literal width, token definition,
choice domain, branch destination, batch compatibility and window. Reject
unknown instructions and missing mandatory targets. Reject nested yields in
a batch. Flag inconsistent rows as unresolved and register the missing scenario.
For instance All Mortals Gone currently pairs None with KillUnit(ChosenUnit).
Investigate the source and dispatch route before assigning behavior.

## Primitive operations

Applicable provisions include [CAST](authorities.md#cast), [ACT](authorities.md#act), [TRAP](authorities.md#trap), [FORM](authorities.md#form).

Resolve named summon targets at generation time. The SummonToken operand
stores a CardId. Under [TOKEN](authorities.md#token), a Frog token can pay a
sacrifice or banishment cost without creating a cemetery or banished card.
The cast_costs tests exercise both routes alongside physical minions.

Each row lists the only allowed domain writes.
Driver bookkeeping and explicitly emitted child calls are additional effects.
The executor must be exhaustive over the enum. A new variant requires a row,
a lowering rule, fixtures and a declared proof scope.

| Operations | Reads, writes and timing |
|---|---|
| DealDamage, DamageSite | Freeze ordered hits. Prepare prevention and replacements per contribution, including repeated hits on one ward. Accumulate saturated i16 totals, apply in unit order, combine death blows and finish once. Site damage uses the site handler. No structural write mid-scan. |
| Heal, GainLife, LoseLife | Resolve live recipients. Clamp ordinary damage relief at zero. Route avatar healing and life loss through current life and Death's Door handlers. Preserve source attribution. |
| DrawSpellbook, DrawAtlas, DiscardRandom | Read ordered zones. Transfer one occurrence per step, using the last deck entry as top. Preserve empty-draw loss, replacement prompts and exact remaining count across children. Stop discards on empty hand. |
| DrawCounted | Count current matching adjacent sites, distinct Void minions or a site-control deficit. Submit the resulting count to the normal draw queue, which owns replacement prompts and interruption. |
| MillSpellbook | Transfer up to the requested count from the controller's Spellbook to their cemetery in top-first order. Update known deck ends. An empty pile ends the transfer. |
| GainMana | Apply to player mana ledger through gain_mana. Preserve source versus spent accounting. |
| SummonToken, ConjureTreasure | Resolve location, validate definition and capacity, append fresh token or artifact rows, invoke required entry windows in order. |
| ModifyPower, GrantKeyword | Saturating i8 addition or keyword OR on temporary or permanent components. Refresh terrain-bound disables on relevant keyword changes. |
| RemoveStealth | Clear existing Stealth marks from the selected units. A later grant can place a new mark. |
| KillUnit, BanishUnit, BounceUnit | Kill marks eligible nonavatar units for destruction. Banish uses the banish handler. Bounce removes eligible nonavatars and returns nontokens to owner hand. Never equate these zone transitions. |
| TapUnit, UntapUnit, DisableUnit, SilenceUnit | Write status. Respect untap blocking and skip rules. Recompute location disables after silence or disable. |
| Dispel, DepthTarget, DepthSite | Read chosen square and region or typed target. Delegate to dispel or subsurface handlers. Preserve artifact versus unit identity. |
| DestroyRandomArtifact | Freeze live artifact IDs and submit the domain to the shared random resolver. Remove only the selected artifact. Printed cards go to their owner's cemetery. A token disappears. The minion's arrival waits for Genesis to finish. |
| RealmFlood, TheFlood, WrathOfTheSea, FloodSite, DestroySite | Terrain writes include timestamps and overlays. Preserve flood choice prompts. Wrath computes adjacent land before flooding, then recomputes water before moving occupants. Destruction uses physical card identity. |
| ForceRegion, MoveTo | Resolve destination, run movement and attachment rules, refresh dependent facts and settle at the specified window. |

The generated Arc Lightning cast exercises this contract. Bind the
NearbyUnit choice, run DealDamage(4, ChosenUnit) as one group and return.
Test an eligible unprotected target, refused distant target, prevention,
lethal outcome and a missing bound ID. This describes a generated clause,
not a claim of complete printed-card coverage. Use Holy Nova to test an
ordered native batch with an earlier ward consumption.

The [combat contract](combat.md) specifies variable costs, spell custody and
when projectile hits form separate damage events. An X-cost cast must retain
the declared quantity independently of payment modifiers.

## Revealing and summoning the top spell

The [generated permissions](../src/generated/rule_permissions.rs) select a
[typed rule](../src/summon/reveal.rs) by printed clause. Both clauses use
the Native route. The existing turn systems own trigger order under
[QUEUE](authorities.md#queue). The table records the implementation of
these two printed abilities. It does not establish a general ruling for
unrelated reveal or replacement effects.

| Clause | Timing | Spellbook | Minion | Other spell |
| --- | --- | --- | --- | --- |
| Mother Nature | Controller’s turn start | Controller | Offer summon here | Leave on top |
| Lilith | Controller’s turn end | Opponent | Summon here | Put on bottom |

1. Select the top card at resolution. An empty book yields no card. When
   tracing, emit one SearchReveal for the card before checking its type.
2. A non-minion follows only the last column. A declined optional summon
   leaves the revealed card on top. An illegal optional placement offers
   no choice. The reveal still occurs.
3. A pending summon retains the revealed card, its owner and the originating
   ability. On acceptance recheck the source, top card and placement before
   removing anything. Preserve the original owner. Use the source’s current
   controller, square and region for entry.
4. Use ordinary effect entry, including replacement and Genesis handling.
   No cast payment occurs. A successful placement uses SpellbookPlacement
   and must never be reported as a cemetery return.

The tests cover [optional placement and disclosure](../tests/catalog_minion_drags.rs)
and [mandatory placement and ownership](../tests/catalog_minion_turn_choices.rs).
The trace is privileged. The controller’s remembered deck ends and a remote
client’s view of a public reveal are separate interfaces.

## Domain owners

| Owner and source modules | Input, output and required scenarios |
|---|---|
| Setup and turns, engine, turn_start, turn_end, turn_order | Format, decks and seed to opening zones, mulligan and first decision. Exercise skipped turns, expiration, explicit discard and terminal handling. |
| Cast, minion_cast, artifact_cast, site_spellcaster, pith_imp, summon | Origin, caster, mana, thresholds, targets to paid placement or program. Test X cost, Harbinger, stolen spells, carried artifacts and replacement bans. |
| Access, cemetery, collection, search, draw, declared_draw, vaults, pact | Eligible occurrences to payments, private reveals, draw queues and zone changes. Test decline, insufficient payment and nested sacrifices. |
| Terrain, site_play, site_rules, rift, realm_flood, water_avatar, subsurface | Square, site identity and overlays to new terrain and derived masks. Test copy, disguise, replacement, wrap and flood expiry. |
| Site Genesis, ecs/site_genesis | Site occurrences to ordered declarations, required targets and settlement returns. Test competing sources, stale targets, cloned decisions and simultaneous damage. |
| Movement, movement_spell, wave_of_eviction, blink | Route and permission to ordered relocations. Test a blocked rider, repeated push, removal and suspended teleport. |
| Combat, dodge_roll, projectile, lance, strike_modifiers, damage_prevention, death | Attack declaration to defender decisions, ordered hits, prevention, mortality and settlement. Test passing pre-defense responses, Dodge Roll with an interrupted move, interception, multiple hits, a nested death and a terminal hit. |
| Status, courts, witch, state | Timestamped sources to effective control, keywords, power, defense and disable flags. Test stacked sources and removal in both orders. Cover changes with effect ordering tests. |
| Registry, hooks for avatars, movement, traps and hooks | Map registered callbacks to reviewed program or native routes. Test hook suppression, alternative choices and no double dispatch. |
| Observation and external clients | Project visible decisions, evaluate branches, record privileged replay separately and preserve telemetry and run provenance. |

## Movement and delayed effects

A relocation commits all moving rows before resolving departure effects. Compare the old occupied squares with the final footprint, including rotations and passengers. Only departed portions can expire disables or transfer a ward. Dropping a plan must leave both unit and site effects untouched. [The departure operations](../codegen/departure_ops.rs) are shared by the DSL and runtime.

Sleep continuations retain their source card, controller, unit and sleep application ID. A replacement sleep cannot grant an earlier continuation. The guard runs on start-trigger execution and again when validating acceptance. The [analysis guide](../codegen/analysis.md) explains how to inspect these dependencies.
