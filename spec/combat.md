# Combat and projectiles

[Specification index](README.md) · [Regression cases](cases.tsv)

## Attack and movement

Applicable provisions include [MOVE](authorities.md#move), [HIT](authorities.md#hit), [DEF](authorities.md#def).

| Stage | State to retain | Next transition |
|---|---|---|
| Walking | Mover ID, path cursor, requested destination and finish mode | Complete each step and its interrupts before advancing. Stop when the mover leaves play. |
| ChooseAttack | Actual location and live mover | Derive targets after arrival effects. Offer ChooseMoveAttack for eligible targets and decline when the prompt exists. Decline routes to interception. |
| Declared | Explicit AttackTarget from MoveAndAttack | An incomplete walk changes this mode to Intercept. Recheck the declared attack at completion. |
| Hunt | Triggered attack on a sampled minion | Keep the target through movement interruptions. Check arrival and eligibility again. Only this mode may attack an ally. |
| BeforeDefense | Battle, target, attack trigger, Wisp eligibility | Offer legal responses. PassAttackResponses advances without spending a spell. Preserve the attacker trigger through evasion. |
| DodgeRoll | Above context plus physical spell, owner and caster | Commit payment once. Offer DodgeRollMove with no move or a permitted destination. The caster and moving ally may differ. |
| FinishDodgeRoll | Battle, trigger, Wisp eligibility, spell and optional completed destination | Finish movement deaths. Consume the destination before calling Vaults. Wait for declared draws. Transfer the spell once to its owner's cemetery, then re-evaluate attack responses. |
| Attack trigger | Attacker and captured trigger context | Resolve after evasion and its Deathrites, before defense. Preserve Captain Baldassare's discard after evasion and Sir Kay's conditional untap. |
| Defense and strikes | Defender order, remaining paths, strike pass and allocations | Finish each interrupted defender's path before starting another. Settle first-strike deaths before deciding who can strike normally. |

Distinguish the generated movement-then-choice sequence from a direct action
that already contains a target. Replay must preserve this distinction. A
newly arrived target can be chosen even when absent at movement declaration.
The two meanings of decline are also distinct. Passing the response window
does not cast a spell. Declining movement after casting still consumes the
spell. Preserve the existing same-region orthogonal destination predicate,
including Void restrictions and the Immobile ally case.

## Costs, ownership and suspension

Applicable provisions include [PAY](authorities.md#pay), [ACT](authorities.md#act), [OWN](authorities.md#own).

Capture a payment quote against one revision with player, physical owner,
origin, caster, origin slot, declared X, base cost, adjustments and final total.
The stolen flag determines whether hand_idx addresses the hand or the stolen
spell list. Check the selected Imp still owns the casting permission. The
caster's controller pays. The physical owner receives the spent spell.
Recompute legality at submission, then move the card to frame escrow once.
Reject invalid origins or insufficient mana without spending or moving cards.

Use the [shared cast cost](../src/courts.rs) for
enumeration and submission. The u16 quote adds printed cost (zero if absent),
Witch tax, each active Court of Equity (one for Elite, two for Unique, zero
otherwise), and two per active nearby Maddening Bells in the caster's region.
Use current edge connectivity and exclude Bells silenced by Acid Rain.
A missing caster location contributes no Bells surcharge. Never add that
surcharge again in the Dodge Roll handler.

| Route | Location used for the quote |
|---|---|
| Unit Magic, Dodge Roll, stolen Magic | Actual casting unit or Imp |
| Site Magic | Selected square and casting region |
| Collection minion | Selected caster, before Harbinger reduction and access fee |
| Avatar-priced minion, artifact and aura routes | Current avatar location |

Check affordability separately for each caster. A target or destination does
not supply the caster's location. Keep X, access fees and discounts separate
from the shared quote. For collection casts subtract the Harbinger discount
with a floor of zero before adding access cost. Include two casters in
different regions and a remote target in the parity corpus.

Unit-cast magic from hand and from Pith Imp now shares one preparation and
resolution path. Preparation checks the caster, mana, thresholds, spell
choices, and declared X before the caller consumes the source occurrence.
Resolution handles costs and the spell's continuation with the original
owner retained. Toolbox still needs a Collection cast origin and a grant
of casting permission to its bearer.

## Projectile sequence

Applicable provisions include [SHOT](authorities.md#shot).

For CastMagicWithX and CastPithMagicWithX retain x as u16. Use widened checked
cost arithmetic before affordable-range conversion. Reject the non-X form for
Arcane Barrage. Never infer shot count from mana spent. Persist owner, player,
card, caster, origin, pattern, direction, remaining u16 and optional piercing
flight including its hit list and damage cursor. Clone these fields at every
choice, including when suspended by a Deathrite.

1. Initialize remaining to X. At zero finalize immediately without asking
   for a direction. A surcharge still applies.
2. With positive X choose one direction for the entire Barrage. Recompute
   the first impact against the current board for each projectile. Preserve
   target order for multiple candidates. A miss still consumes one shot.
3. Consume the shot before yielding to settlement. Apply prevention per hit,
   settle the event and complete any children before tracing the next shot.
   Never replay an impact on return. Follow the terminal cleanup path if
   the game ends. Otherwise finalize at zero exactly once.
4. Keep separate policies for Ice Shards, which resets direction between
   shots, Firebolts, which retains its direction, Heat Ray, which batches
   its recorded hits, and Ice Lance, which can settle a Deathrite between damage choices.

For positive damage on an enabled, unsilenced Seirawan Hydra, compare the
saturated damage total with current defense. Reset damage to zero only if
strictly below defense. Test six separate one-point shots against a single
simultaneous group of two three-point contributions. The Hydra survives the
shots and dies to the group in the existing fixture. Keep Ironclad prevention
per contribution before accumulation. Life loss bypasses damage prevention.

## Verification requirements

Run the named [scenario tests](cases.tsv) with replay enabled. Record the
decision, remaining work, player mana, physical spell location, live targets,
pending scan, return slot and event order after each yield. Fork a branch at
the Vaults draw and a projectile hit. A refused response must preserve the
full snapshot. Require the original branch to match uninterrupted execution
after the clone takes an alternative. These fork checks are new requirements.

The Lean projectile model proves that spent and remaining shots sum to X in
every modeled prefix, a child return leaves both counts intact, and completion
requires zero remaining shots and no pending child. The paired projectile
fixtures check that Deathrites own the next decision while the projectile
waits, and that Firebolts and Ice Lance resume at the next unspent shot or
damage entry. The Lean Dodge Roll model keeps the spell in
escrow through Vaults and Chains. Returning from Vaults consumes the move and
enables at most one cemetery transfer. The paired Rust fixture compares
ordered offers, refusal, state and events through this shared stack and
exercises both Chains branches and deck-out. Custody for other spell routes
and differential execution of the Dodge Roll model remain open.
