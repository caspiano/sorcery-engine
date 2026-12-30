use crate::effects::{HookKind, TraceHit};
use crate::engine::DeckChoice;
use crate::grid::bit;
use crate::state::{GameState, PlayerId};
use smallvec::SmallVec;

use crate::generated_rule_permissions::CastResponse;

pub(crate) fn cast_sources(state: &GameState, player: PlayerId, sites: u32) -> SmallVec<[u16; 1]> {
    state
        .auras
        .iter()
        .filter(|aura| {
            matches!(aura.card.cast_response(),Some(CastResponse::BeastOrFaerieOnAffectedSite{..}))
                && aura.sq_mask & sites != 0
                && !crate::ecs::forms::aura_abilities_suppressed(state, aura)
                && crate::ecs::forms::aura_controller(state, aura) == player
        })
        .map(|aura| aura.id)
        .collect()
}

pub(crate) fn resolve_draw<const TRACE: bool>(
    state: &mut GameState,
    id: u16,
    player: PlayerId,
    trace: &mut Vec<TraceHit>,
) {
    let Some(aura) = state
        .auras
        .iter()
        .find(|aura| aura.id == id && matches!(aura.card.cast_response(),Some(CastResponse::BeastOrFaerieOnAffectedSite{..})))
    else {
        return;
    };
    if TRACE {
        trace.push(TraceHit {
            card: aura.card,
            controller: player,
            hook_kind: HookKind::SpellCast,
        });
    }
    #[cfg(feature = "ecs-replay")]
    crate::ecs::snapshot::cast_route(aura.card, "Native", "sylvan_splendor::resolve_draw");
    let Some(CastResponse::BeastOrFaerieOnAffectedSite{spells,..})=aura.card.cast_response() else{return};
    crate::resolution::draw::cards::<TRACE>(state, player, DeckChoice::Spellbook, spells, trace);
}

pub(crate) fn attacked_site_sources(
    state: &GameState,
    sq: u8,
) -> SmallVec<[(u16, PlayerId); 1]> {
    state
        .auras
        .iter()
        .filter(|aura| {
            matches!(aura.card.cast_response(),Some(CastResponse::BeastOrFaerieOnAffectedSite{dispel_on_attack:true,..}))
                && aura.sq_mask & bit(sq) != 0
                && !crate::ecs::forms::aura_abilities_suppressed(state, aura)
        })
        .map(|aura| (aura.id, crate::ecs::forms::aura_controller(state, aura)))
        .collect()
}

pub(crate) fn successfully_attacked<const TRACE: bool>(
    state: &mut GameState,
    aura_id: u16,
    controller: PlayerId,
    trace: &mut Vec<TraceHit>,
) {
    let Some(card) = state
        .auras
        .iter()
        .find(|aura| aura.id == aura_id && matches!(aura.card.cast_response(),Some(CastResponse::BeastOrFaerieOnAffectedSite{dispel_on_attack:true,..})))
        .map(|aura| aura.card)
    else {
        return;
    };
    if TRACE {
        trace.push(TraceHit {
            card,
            controller,
            hook_kind: HookKind::AuraDispelled { aura_id },
        });
    }
    #[cfg(feature = "ecs-replay")]
    crate::ecs::snapshot::clause_route(card, "Trigger", "Native", "sylvan_splendor::successfully_attacked");
    crate::turn::aura::remove(state, aura_id);
}
