//! A site supplies the rule. The action supplies only the player's choice.
use super::rules::SiteBoardRule;
use crate::game::ActionError;
use crate::ecs::geometry::squares;
use crate::effects::{HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, SiteTarget, check_state_based_with};
use crate::generated_rule_permissions::SiteSacrifice;
use crate::grid::{NUM_SQUARES, adjacent_area, adjacent_mask, bit, nearby_mask};
use crate::state::{GameState, PlayerId, Site};

#[derive(Clone, Copy)]
enum Effect {
    Flood,
    SacrificeToDestroy,
}

/// Expansion and validation use the same rule and the same target mask.
fn targets(state: &GameState, player: PlayerId, site: &Site) -> Option<(Effect, u32)> {
    if site.controller != player || site.is_rubble {
        return None;
    }
    let (effect, area) =
        if site.card.site_board_rule() == Some(SiteBoardRule::FloodAdjacentOncePerTurn) {
            if site.activated_this_turn {
                return None;
            }
            (
                Effect::Flood,
                adjacent_area(site.sq, state.edges_connected()),
            )
        } else if let Some(SiteSacrifice::DestroySite { diagonal }) = site.card.site_sacrifice() {
            if state.acid_rain_at(site.sq) {
                return None;
            }
            let area = if diagonal { nearby_mask } else { adjacent_mask };
            (
                Effect::SacrificeToDestroy,
                area(site.sq, state.edges_connected()),
            )
        } else {
            return None;
        };
    if state.site_is_silenced(site.sq) {
        return None;
    }
    let area = match effect {
        Effect::Flood => area,
        Effect::SacrificeToDestroy => area & !bit(site.sq),
    };
    let mask = squares(area)
        .filter(|&sq| state.sites[usize::from(sq)].is_some())
        .fold(0, |mask, sq| mask | bit(sq));
    Some((effect, mask))
}

pub(crate) fn offer(
    state: &GameState, player: PlayerId, site: &Site, silence: &mut Option<u32>, out: &mut Vec<Action>,
) {
    if crate::catalog::sites_auras::site_active_with_silence(state, site, silence) {
        let mut emit = |target| out.push(Action::ActivateSite { sq: site.sq, target });
        if let Some(act) = site.card.site_activation() {
            let _ = crate::catalog::site_modifiers::visit_targets(state, player, site, act, &mut emit);
        }
        crate::catalog::site_triggers::visit_site_targets(state, player, site, &mut emit);
        crate::catalog::zone_choices::visit_site_targets(state, player, site, emit);
    }
    crate::collection::offer_site_sacrifice(state, player, site, out);
    crate::movement::site::offer_flight(state, player, site, out);
    if let Some((_, mask)) = targets(state, player, site) {
        out.extend(squares(mask).map(|sq| Action::ActivateSite {
            sq: site.sq,
            target: SiteTarget::Site(sq),
        }));
    }
}

pub(crate) fn apply<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    sq: u8,
    target: SiteTarget,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), ActionError> {
    let site = state.sites.get(usize::from(sq)).copied().flatten().ok_or("missing site")?;
    if crate::catalog::sites_auras::site_active(state, &site) {
        if let Some(act) = site.card.site_activation() {
            return crate::catalog::site_modifiers::resolve_site_activation_with::<TRACE>(
                state, player, site, act, target, registry, trace,
            );
        }
        let resolved = crate::catalog::site_triggers::activate_site::<TRACE, R>(
            state, player, site, target, registry, trace,
        )? || crate::catalog::zone_choices::activate_site::<TRACE>(state, player, site, target, trace)?;
        if resolved {
            check_state_based_with::<TRACE, R>(state, registry, trace);
            return Ok(());
        }
    }
    match target {
        SiteTarget::Offering(id) => crate::collection::activate_site_sacrifice::<TRACE, R>(
            state, player, sq, id, registry, trace,
        ).map_err(ActionError::RuleViolation),
        SiteTarget::Destination(to) => {
            crate::movement::site::fly_site::<TRACE, R>(state, player, sq, to, registry, trace).map_err(ActionError::InvalidTarget)
        }
        SiteTarget::Site(to) => {
            let (effect, mask) = targets(state, player, &site).ok_or("site ability unavailable")?;
            if usize::from(to) >= NUM_SQUARES || mask & bit(to) == 0 {
                return Err(ActionError::InvalidTarget("illegal site target"));
            }
            match effect {
                Effect::Flood => flood::<TRACE, R>(state, player, site, to, registry, trace),
                Effect::SacrificeToDestroy => {
                    sacrifice_to_destroy::<TRACE, R>(state, player, sq, to, registry, trace)
                }
            }
            Ok(())
        }
        _ => Err(ActionError::RuleViolation("unavailable site activation")),
    }
}

fn flood<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    site: Site,
    to: u8,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    state.sites[usize::from(site.sq)]
        .as_mut()
        .expect("validated site")
        .activated_this_turn = true;
    if TRACE {
        trace.push(TraceHit {
            card: site.card,
            controller: player,
            hook_kind: HookKind::Activate,
        });
    }
    crate::effects::flood_sites::<TRACE>(
        state,
        bit(to),
        player,
        crate::effects::Duration::EndOfTurn,
        trace,
    );
    check_state_based_with::<TRACE, R>(state, registry, trace);
}

fn sacrifice_to_destroy<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    sq: u8,
    target_sq: u8,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let (card, owner) =
        crate::effects::take_site_as_rubble::<TRACE>(state, sq, player, true, trace)
            .expect("validated site");
    if TRACE {
        trace.push(TraceHit {
            card,
            controller: player,
            hook_kind: HookKind::Activate,
        });
    }
    crate::effects::destroy_site::<TRACE>(state, target_sq, player, trace);
    finish_sacrifice::<TRACE, R>(state, card, owner, registry, trace);
}

/// A site paid as an activation cost leaves the realm immediately but stays
/// off the cemetery pile through the effect and the deaths it caused.
pub(crate) fn finish_sacrifice<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    card: crate::cards::CardId,
    owner: PlayerId,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    check_state_based_with::<TRACE, R>(state, registry, trace);
    if state.death_flow.is_some() {
        let frame = state
            .frame_ids
            .allocate_frame()
            .expect("available site frame ID");
        crate::resolution::death::attach_caller(
            state,
            Some(frame),
            crate::resolution::death::Continuation::SiteSacrifice { card, owner },
        );
    } else {
        state.put_in_cemetery(owner, card);
    }
}
