use crate::cards::CardId;
use crate::ecs::geometry;
use crate::ecs::lifecycle::{ArtifactDestination, ArtifactOrder, remove_artifact_at};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::grid::{GRID_H, GRID_W, xy_of};
use crate::state::{Artifact, GameState, PlayerId, UNIT_CAPACITY};

pub(crate) fn is_device(card: CardId) -> bool {
    matches!(card.relic_event(),Some(crate::generated_rule_permissions::RelicEvent::EndTurnCountdown{..}))
}

pub(crate) fn enter(state: &mut GameState, artifact: Artifact) {
    if let Some(crate::generated_rule_permissions::RelicEvent::EndTurnCountdown{counters,..})=artifact.card.relic_event() {
        state.artifact_counters.push((artifact.id, counters));
    }
}

/// Resolve the occurrence that declared the trigger. Another artifact may
/// have removed it before its place in the end-of-turn order.
pub(crate) fn tick<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    id: u16,
    card: CardId,
    controller: PlayerId,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let Some((_, counters)) = state
        .artifact_counters
        .iter_mut()
        .find(|(source, _)| *source == id)
    else {
        return;
    };
    if TRACE {
        trace.push(TraceHit {
            card,
            controller,
            hook_kind: HookKind::EndOfTurn,
        });
    }
    *counters -= 1;
    if *counters == 0 {
        let device = state.artifact_source(id).expect("live Doomsday Device counter");
        detonate::<TRACE, R>(state, device, controller, registry, trace);
    }
}

fn detonate<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    device: Artifact,
    controller: PlayerId,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let Some(crate::generated_rule_permissions::RelicEvent::EndTurnCountdown{quadrant,..})=device.card.relic_event() else {return};
    let wrap = state.edges_connected();
    let mut hits = Vec::with_capacity(UNIT_CAPACITY);
    for unit in &state.units {
        for at in geometry::locations(state, unit).filter(|at| at.region == device.region) {
            let amount = grid_damage(device.sq, at.sq, wrap,&quadrant);
            if amount > 0 {
                hits.push((unit.id, amount));
            }
        }
    }

    if let Some(index) = state.artifacts.iter().position(|artifact| artifact.id == device.id) {
        remove_artifact_at(state, index, ArtifactDestination::Cemetery, ArtifactOrder::KeepOrder)
            .expect("detonating Doomsday Device preserves artifact custody");
    } else {
        // An animated one is destroyed with whatever it kills.
        hits.retain(|&(id, _)| id != device.id);
        crate::effects::kill_unit_id(state, device.id);
    }
    let ctx = EffectCtx {
        source_card: device.card,
        source_unit: None,
        controller,
        sq: device.sq,
        region: device.region,
        target_unit: None,
        target_sq: None,
    };
    crate::damage::scripted::start_effect::<TRACE, R>(
        state,
        ctx,
        hits,
        crate::damage::scripted::Return::Settlement,
        registry,
        trace,
    );
}

fn grid_damage(center: u8, square: u8, wrap: bool,quadrant:&[[i16;3];3]) -> i16 {
    let (cx, cy) = xy_of(center);
    let (x, y) = xy_of(square);
    let dx = cx.abs_diff(x);
    let dy = cy.abs_diff(y);
    let (dx, dy) = if wrap {
        (dx.min(GRID_W - dx), dy.min(GRID_H - dy))
    } else {
        (dx, dy)
    };
    // The printed five-by-five grid is symmetric in both directions.
    quadrant
        .get(dy)
        .and_then(|row| row.get(dx))
        .copied()
        .unwrap_or(0)
}
