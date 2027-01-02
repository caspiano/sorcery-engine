//! The choice emitted by a registered unit is the choice its evaluator receives.
use super::{Activation, DeckChoice};
use crate::effects::{CatalogAbility, CatalogActivation, EffectCtx, HookKind, ScriptRegistry, TraceHit, UnitAbility};
use crate::engine::check_state_based_with;
use crate::generated_rule_permissions::AvatarActivation;
use crate::state::{GameState, PlayerId, Unit};

/// Check the same registration and choice used for action enumeration.
/// A grant changes the definition in this local view only.
pub(crate) fn registration(
    state: &GameState, unit: &Unit, input: Activation, registry: &impl ScriptRegistry,
) -> Option<UnitAbility> {
    let slot = match input {
        Activation::Printed { slot, .. } => slot,
        _ => 0,
    };
    let ability = registry.unit_ability(unit.card, slot)?;
    let mut legal = false;
    ability.legal_choices(state, unit, slot, |candidate| legal |= candidate == input);
    legal.then_some(ability)
}

/// Return false for grants from another source, such as an ability acquired
/// from a card in hand. A matching printed slot belongs to its registration.
pub(crate) fn activate<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    unit: Unit,
    input: Activation,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<bool, &'static str> {
    let (slot, target_sq, target_unit) = match input {
        Activation::Printed {
            slot,
            target_sq,
            target_unit,
        } => (slot, target_sq, target_unit),
        _ => (0, None, None),
    };
    let Some(ability) = registration(state, &unit, input, registry) else {
        if matches!(input, Activation::Printed { .. }) && registry.unit_ability(unit.card, slot).is_some() {
            return Err("illegal ability choice");
        }
        return Ok(false);
    };
    if unit.controller != player {
        return Err("unit not controlled");
    }
    let ctx = EffectCtx {
        source_card: unit.card,
        source_unit: Some(unit.id),
        controller: player,
        sq: unit.sq,
        region: unit.region,
        target_sq,
        target_unit,
    };
    if ability.once_per_turn() {
        crate::abilities_layer::use_up(state, unit.id, unit.card);
    }
    use crate::hooks::minions::activated::UnitActivated;
    if let UnitAbility::Catalog(CatalogAbility(CatalogActivation::Explicit(rule))) = ability
        && matches!(rule.effect,
            UnitActivated::BreakStealthDestroyNearby { .. }
            | UnitActivated::BreakStealthDisableNearby { .. })
    {
        let index = state.unit_index(unit.id).ok_or("missing unit")?;
        state.units[index].interact();
    }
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
        state.tap(unit.id);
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
            UnitAbility::Catalog(CatalogAbility(CatalogActivation::Targeted(rule))) => {
                crate::hooks::units_artifacts::run_resolve::<TRACE, R>(
                    state, &ctx, rule.effect, registry, trace,
                );
                return Ok(true);
            }
            UnitAbility::Catalog(CatalogAbility(CatalogActivation::Explicit(rule))) => {
                let mut hits = Vec::new();
                crate::hooks::minions::activated::resolve_input(state, &ctx, input, rule.effect, &mut hits);
                if !hits.is_empty() {
                    use crate::damage::scripted::{self, Return};
                    scripted::start_effect::<TRACE, R>(state, ctx, hits, Return::Settlement, registry, trace);
                    return Ok(true);
                }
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
