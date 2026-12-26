//! Directional activations, plus projectiles launched by spells and end triggers.

use crate::cards::CardId;
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, check_state_based_with, Activation};
use crate::generated_cards::UNDEAD_MINION_TYPE;
use crate::generated_rule_permissions::{Aim, AimCost, AimEffect};
use crate::grid::CardinalDirection;
use crate::combat::projectile::{SpellShot, UnitShot, shoot_from_unit};
use crate::state::{GameState, Phase, PlayerId, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnitProjectileRule {
    SacrificeUndeadShoot { damage: i16 },
    EndTurnShoot { damage: i16 },
}

const BONE_SPEAR_DAMAGE: i16 = 3;

// --- Bone Spear ---

/// Any Undead minion the caster's controller has in the realm may be sacrificed.
pub(crate) fn magic_choices(state: &GameState, caster: &Unit, mut add: impl FnMut(Option<u8>, Option<u16>)) {
    for unit in &state.units {
        if sacrificable_undead(state, unit, caster.controller) {
            add(None, Some(unit.id));
        }
    }
}

fn sacrificable_undead(state: &GameState, unit: &Unit, player: PlayerId) -> bool {
    !unit.is_avatar
        && unit.controller == player
        && !unit.marked_for_death
        && state.effective_minion_types(unit) & UNDEAD_MINION_TYPE != 0
}

/// Resolve Bone Spear.
pub(crate) fn bone_spear<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: EffectCtx,
    owner: PlayerId,
    copied: bool,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> bool {
    if TRACE {
        trace.push(TraceHit { card: ctx.source_card, controller: ctx.controller, hook_kind: HookKind::Cast });
    }
    let victim = ctx
        .target_unit
        .and_then(|id| state.unit_index(id))
        .map(|index| state.units[index])
        .filter(|unit| sacrificable_undead(state, unit, ctx.controller));
    let Some(victim) = victim else {
        if !copied {
            state.put_in_cemetery(owner, ctx.source_card);
        }
        check_state_based_with::<TRACE, R>(state, registry, trace);
        return true;
    };
    let damage = match ctx.source_card.unit_projectile_rule() {
        Some(UnitProjectileRule::SacrificeUndeadShoot { damage }) => damage,
        _ => BONE_SPEAR_DAMAGE,
    };
    let shot = UnitShot {
        damage,
        direction: None,
        spell: Some(SpellShot { card: ctx.source_card, owner, copied, caster: ctx.source_unit }),
        sacrifice: true,
    };
    shoot_from_unit::<TRACE, R>(state, ctx.controller, &victim, shot, registry, trace);
    true
}

// --- Activated abilities ---

fn available(state: &GameState, unit: &Unit) -> Option<Aim> {
    let plan = unit.card.aim()?;
    if unit.silenced || unit.is_disabled() {
        return None;
    }
    let ready = match plan.cost {
        AimCost::Tap => !unit.tapped && (unit.entered_turn != state.turn
            || state.unit_keywords(unit).has(crate::cards::Keywords::CHARGE)),
        AimCost::OncePerTurn => unit.turn_actions & Unit::AIMED == 0,
        AimCost::OncePerGame => !state.minion_entry.spent_aims.contains(&unit.id),
    };
    ready.then_some(plan)
}

fn legal_direction(state: &GameState, unit: &Unit, effect: AimEffect, direction: CardinalDirection) -> bool {
    match effect {
        AimEffect::Volley(_) => crate::catalog::minion_flights::has_volley_target(state, unit, direction),
        AimEffect::Projectile(_) | AimEffect::LethalArea(_) => true,
    }
}

pub(crate) fn offer_abilities(state: &GameState, player: PlayerId, out: &mut Vec<Action>) {
    if state.active_player != player || state.phase != Phase::Main {
        return;
    }
    for unit in state.units.iter().filter(|unit| unit.controller == player) {
        let Some(plan) = available(state, unit) else { continue };
        for direction in CardinalDirection::ALL {
            if !legal_direction(state, unit, plan.effect, direction) {
                continue;
            }
            out.push(Action::ActivateAbility { source_id: unit.id, ability: Activation::Aim(direction) });
        }
    }
}

pub(crate) fn activate_ability<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    source_id: u16,
    direction: CardinalDirection,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let index = state.unit_index(source_id).ok_or("no unit")?;
    let unit = state.units[index];
    if state.active_player != player || state.phase != Phase::Main || unit.controller != player {
        return Err("illegal ability");
    }
    let Aim {cost, effect} = available(state, &unit).ok_or("illegal ability")?;
    if !legal_direction(state, &unit, effect, direction) {
        return Err("volley has no targets");
    }
    match cost {
        AimCost::Tap => state.units[index].tapped = true,
        AimCost::OncePerTurn => state.units[index].turn_actions |= Unit::AIMED,
        AimCost::OncePerGame => state.minion_entry.spent_aims.push(source_id),
    }
    state.units[index].interact();
    if TRACE {
        trace.push(TraceHit { card: unit.card, controller: player, hook_kind: HookKind::Activate });
    }
    match effect {
        AimEffect::Projectile(damage) => {
            shoot_from_unit::<TRACE, R>(state, player, &unit, UnitShot::new(damage).facing(direction), registry, trace);
            if state.projectile.is_none() {
                check_state_based_with::<TRACE, R>(state, registry, trace);
            }
        }
        AimEffect::LethalArea(grid) => {
            // The damage continuation owns settlement, including immediate completion.
            crate::catalog::area_effects::lethal_area::<TRACE, R>(
                state, player, index, direction, grid, registry, trace,
            );
        }
        AimEffect::Volley(damage) => {
            crate::catalog::minion_flights::start_volley::<TRACE>(state, player, index, direction, damage, trace);
            check_state_based_with::<TRACE, R>(state, registry, trace);
        }
    }
    Ok(())
}

// --- End of turn ---

pub(crate) fn has_end_trigger(card: CardId) -> bool {
    matches!(card.unit_projectile_rule(), Some(UnitProjectileRule::EndTurnShoot { .. }))
}

/// Colicky Dragonettes shoot a projectile for 1 damage in a direction their controller picks.
pub(crate) fn end_of_turn<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: &EffectCtx,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> bool {
    let Some(UnitProjectileRule::EndTurnShoot { damage }) = ctx.source_card.unit_projectile_rule() else {
        return false;
    };
    let source = ctx
        .source_unit
        .and_then(|id| state.unit_index(id))
        .map(|index| state.units[index])
        .filter(|unit| unit.card == ctx.source_card);
    if let Some(source) = source {
        if TRACE {
            trace.push(TraceHit { card: source.card, controller: ctx.controller, hook_kind: HookKind::EndOfTurn });
        }
        shoot_from_unit::<TRACE, R>(state, ctx.controller, &source, UnitShot::new(damage), registry, trace);
    }
    true
}
