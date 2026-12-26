//! One tap can free a captive from one chosen restraint.
//! The rules differ in range, cost and how the disable is removed.

use crate::cards::Keywords;
use crate::ecs::geometry;
use crate::effects::{HookKind, TraceHit};
use crate::engine::{Action, Activation, Restraint};
use crate::state::{GameState, Phase, PlayerId, Unit};

fn captives(state: &GameState, restraint: Restraint) -> &[u16] {
    match restraint {
        Restraint::Binding => &state.zone_choices.bound,
        Restraint::Cocoon => &state.minion_flights.cocooned,
    }
}

fn can_free(
    state: &GameState,
    player: PlayerId,
    source: &Unit,
    captive: &Unit,
    restraint: Restraint,
) -> bool {
    if source.id == captive.id || source.tapped || !source.is_alive() {
        return false;
    }
    match restraint {
        Restraint::Binding => {
            state.can_cast_spells(player, source)
                && (source.entered_turn != state.turn
                    || state.unit_keywords(source).has(Keywords::CHARGE))
                && geometry::in_proximity(state, source, captive, false)
        }
        Restraint::Cocoon => {
            source.controller == player
                && !source.is_disabled()
                && !source.silenced
                && captive.is_alive()
                && geometry::units_share_location(state, source, captive)
        }
    }
}

pub(crate) fn offer(
    state: &GameState,
    player: PlayerId,
    restraint: Restraint,
    out: &mut Vec<Action>,
) {
    if state.active_player != player || state.phase != Phase::Main {
        return;
    }
    for &unit_id in captives(state, restraint) {
        let Some(slot) = state.unit_index(unit_id) else {
            continue;
        };
        for source in &state.units {
            if can_free(state, player, source, &state.units[slot], restraint) {
                out.push(Action::activate(
                    source.id,
                    Activation::FreeCaptive { unit_id, restraint },
                ));
            }
        }
    }
}

pub(crate) fn activate<const TRACE: bool>(
    state: &mut GameState,
    player: PlayerId,
    source_id: u16,
    unit_id: u16,
    restraint: Restraint,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let source = state.unit_index(source_id).ok_or("missing rescuer")?;
    let captive = state.unit_index(unit_id).ok_or("missing captive")?;
    if state.active_player != player
        || state.phase != Phase::Main
        || !captives(state, restraint).contains(&unit_id)
        || !can_free(
            state,
            player,
            &state.units[source],
            &state.units[captive],
            restraint,
        )
    {
        return Err("illegal release");
    }
    state
        .kill_credit
        .record(crate::ecs::credit::Cause::Ability, Some(source_id), None);
    if TRACE {
        trace.push(TraceHit {
            card: state.units[source].card,
            controller: player,
            hook_kind: HookKind::Activate,
        });
    }
    state.units[source].tapped = true;
    match restraint {
        Restraint::Binding => {
            state.zone_choices.bound.retain(|&id| id != unit_id);
            if !super::site_triggers::holds_disable(state, &state.units[captive]) {
                state.units[captive].disabled = false;
            }
        }
        Restraint::Cocoon => {
            state.units[source].interact();
            state.minion_flights.cocooned.retain(|&id| id != unit_id);
        }
    }
    state.refresh_ongoing_effects();
    Ok(())
}
