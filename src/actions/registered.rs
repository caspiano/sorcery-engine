//! The choice emitted by a registered unit is the choice its evaluator receives.
use super::{Activation, DeckChoice};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit, UnitAbility};
use crate::engine::check_state_based_with;
use crate::generated_rule_permissions::AvatarActivation;
use crate::state::{GameState, PlayerId, Unit};

/// Return false for grants from another source, such as an ability acquired
/// from a card in hand. A matching printed slot belongs to its registration.
pub(crate) fn activate<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    source_id: u16,
    input: Activation,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<bool, &'static str> {
    let Some(index) = state.unit_index(source_id) else {
        return Ok(false);
    };
    let unit = state.units[index];
    let (slot, target_sq, target_unit) = match input {
        Activation::Printed {
            slot,
            target_sq,
            target_unit,
        } => (slot, target_sq, target_unit),
        _ => (0, None, None),
    };
    let Some(ability) = registry.unit_ability(unit.card, slot) else {
        return Ok(false);
    };
    let mut legal = false;
    ability.legal_choices(state, &unit, slot, |candidate| legal |= candidate == input);
    if !legal {
        if matches!(input, Activation::Printed { .. }) {
            return Err("illegal ability choice");
        }
        return Ok(false);
    }
    if unit.controller != player {
        return Err("unit not controlled");
    }
    let ctx = EffectCtx {
        source_card: unit.card,
        source_unit: Some(source_id),
        controller: player,
        sq: unit.sq,
        region: unit.region,
        target_sq,
        target_unit,
    };
    if ability.once_per_turn() {
        state.units[index].turn_actions |= Unit::ACTIVATED;
    }
    state.units[index].interact();
    if TRACE {
        trace.push(TraceHit {
            card: unit.card,
            controller: player,
            hook_kind: HookKind::Activate,
        });
    }
    if let Some(AvatarActivation::TapDraw { spells }) = unit.card.avatar_activation()
        && matches!(input, Activation::Printed { slot: 0, .. })
    {
        state.units[index].tapped = true;
        crate::resolution::draw::cards::<TRACE>(
            state,
            player,
            DeckChoice::Spellbook,
            spells.into(),
            trace,
        );
    } else {
        state
            .kill_credit
            .record(crate::ecs::credit::Cause::Ability, Some(unit.id), None);
        match ability {
            UnitAbility::Catalog(rule) => {
                crate::hooks::units_artifacts::run_resolve::<TRACE, R>(
                    state, &ctx, rule.0.effect, registry, trace,
                );
                return Ok(true);
            }
            UnitAbility::Targeted { resolve, .. } => resolve(state, &ctx),
            UnitAbility::Explicit { resolve, .. } => resolve(state, &ctx, input),
        }
        if state.projectile.is_some() {
            crate::combat::projectile::resume::<TRACE, R>(state, registry, trace);
        }
        crate::catalog::forced_travel::run_queued::<TRACE, R>(state, registry, trace);
    }
    if crate::resolution::draw::pending(state).is_none() {
        check_state_based_with::<TRACE, R>(state, registry, trace);
    }
    Ok(true)
}
