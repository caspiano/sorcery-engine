//! Orb of Ba'al Berith copies a Magic already on the Storyline.
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::CastTarget;
use crate::grid::{Loc, bit, nearby_mask};
use crate::state::{Artifact, GameState, PlayerId};
use crate::unit_magic::PreparedMagic;
use smallvec::SmallVec;

use crate::generated_rule_permissions::CastResponse;

pub(crate) fn capture(state: &GameState, ctx: EffectCtx) -> SmallVec<[(u16, PlayerId); 1]> {
    let mut sources = SmallVec::new();
    let origin = Loc {
        sq: ctx.sq,
        region: ctx.region,
    };
    // Projectiles choose their launch location later, and combat responses
    // bind an attack or defense. Their casters have no declared cast portion.
    let occupied_caster = ctx
        .source_unit
        .filter(|_| {
            crate::combat::projectile::is_projectile_spell(ctx.source_card)
                || crate::generated_effects::is_combat_spell(ctx.source_card)
        })
        .and_then(|id| state.unit_index(id))
        .map(|index| &state.units[index])
        .filter(|unit| unit.footprint.is_some());
    let wrap = state.edges_connected();
    for artifact in &state.artifacts {
        let Some(CastResponse::CopyNearbyMagic{once_per_turn,diagonal})=artifact.card.cast_response() else{continue};
        if state.artifact_silenced_by_acid_rain(artifact)
            || (once_per_turn && state.orbs_copied.contains(&(artifact.id, state.turn)))
        {
            continue;
        }
        let orb_regions = crate::ecs::geometry::regions_at(
            state,
            Loc {
                sq: artifact.sq,
                region: artifact.region,
            },
        );
        let nearby = |from: Loc| {
            (if diagonal{nearby_mask(from.sq,wrap)}else{crate::grid::adjacent_area(from.sq,wrap)}) & bit(artifact.sq) != 0
                && crate::ecs::geometry::regions_at(state, from) & orb_regions != 0
        };
        if !occupied_caster.map_or_else(
            || nearby(origin),
            |unit| crate::ecs::geometry::locations(state, unit).any(nearby),
        ) {
            continue;
        }
        if let Some(controller) = state.artifact_controller(artifact) {
            sources.push((artifact.id, controller));
        }
    }
    sources
}

pub(crate) fn commit(state: &mut GameState, sources: &[(u16, PlayerId)]) {
    if !sources.is_empty() {
        state.orbs_copied.retain(|&(_, turn)| turn == state.turn);
        state
            .orbs_copied
            .extend(sources.iter().map(|&(id, _)| (id, state.turn)));
    }
}

pub(crate) fn live_source(state: &GameState, id: u16) -> Option<&Artifact> {
    state
        .artifacts
        .iter()
        .find(|artifact| artifact.id == id && matches!(artifact.card.cast_response(),Some(CastResponse::CopyNearbyMagic{..})))
}

pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    id: u16,
    (magic, owner): (PreparedMagic, PlayerId),
    target: Option<CastTarget>,
    extra: &[u16],
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let Some(orb) = live_source(state, id) else {
        return;
    };
    let Some(copy) = magic.copy_from_orb(state, orb, target) else {
        return;
    };
    let ctx = copy.context();
    if let Some(rule) = crate::casting::costs::extra(ctx.source_card) {
        let locked = crate::casting::costs::locked_targets(state, ctx.controller, ctx.source_card);
        let targets = if extra.is_empty() { locked } else { extra };
        if targets.len() != locked.len() || targets.len() < usize::from(rule.min) {
            return;
        }
        let caster = crate::casting::permanent::caster_at_artifact(state, ctx.controller, orb);
        for (index, id) in targets.iter().enumerate() {
            let first = crate::casting::costs::assigned_actor(state, ctx.controller, ctx.source_card, index).or(ctx.target_unit);
            if !rule.choices(state, &caster, ctx.source_card, first, &targets[..index]).contains(id) {
                return;
            }
        }
    }
    record::<TRACE>(orb.card, ctx.controller, trace);
    if crate::casting::costs::extra(ctx.source_card).is_some() {
        crate::casting::costs::copy_targets(state, ctx.controller, ctx.source_card, extra);
    }
    copy.resolve::<TRACE, R>(state, owner, registry, trace);
}

pub(crate) fn combat_copy<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    id: u16,
    battle: crate::combat::Battle,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if let Some(orb) = live_source(state, id) {
        record::<TRACE>(orb.card, battle.player(), trace);
        crate::combat::copy_response_magic::<TRACE, R>(state, battle, id, registry, trace);
    }
}

fn record<const TRACE: bool>(
    card: crate::cards::CardId,
    controller: PlayerId,
    trace: &mut Vec<TraceHit>,
) {
    if TRACE {
        trace.push(TraceHit {
            card,
            controller,
            hook_kind: HookKind::SpellCast,
        });
    }
    #[cfg(feature = "ecs-replay")]
    crate::ecs::snapshot::cast_route(card, "Native", "orb::resolve");
}
