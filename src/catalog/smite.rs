//! Smite resolves either a physical strike or Magic banishment.
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit};
use crate::state::GameState;
use crate::unit_magic::FinalZone;

pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: EffectCtx,
    zone: FinalZone,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    ctx.trace_native_cast::<TRACE>(trace, "smite::resolve");
    if let (Some(source), Some(target)) = (ctx.source_unit, ctx.target_unit)
        && let Some(index) = state.unit_index(target)
    {
        let unit = state.units[index];
        if !crate::effects::consume_ward(&mut state.units[index]) {
            if matches!(ctx.source_card.spell_plan(),Some(crate::generated_rule_permissions::SpellPlan::StrikeAdjacentEnemy{banish_evil:true,..})) && !unit.is_avatar && state.treats_as_evil(&unit, ctx.controller) {
                if !state.unit_protected_from_magic(&unit) {
                    crate::effects::banish_minion(state, target, false);
                }
            } else {
                crate::damage::scripted::start_strike::<TRACE, R>(
                    state,
                    source,
                    target,
                    crate::damage::scripted::Return::Spell(zone),
                    registry,
                    trace,
                );
                return;
            }
        }
    }
    crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
    zone.after_deaths(state);
}
