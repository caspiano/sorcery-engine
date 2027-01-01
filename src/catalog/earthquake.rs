//! Earthquake's site permutation and subsequent shared burrowing operation.
use crate::ecs::access::{AccessPayload, AccessPrompt};
use crate::effects::{HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, SiteSelection, SlotOrder, check_state_based_with};
use crate::grid::{CardinalDirection, NUM_SQUARES, Region, bit};
use crate::state::{GameState, Phase, PlayerId};
use crate::unit_magic::FinalZone;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Earthquake {
    player: PlayerId,
    zone: FinalZone,
}

fn area(anchor: u8, wrap: bool) -> Option<[u8; 4]> {
    if usize::from(anchor) >= NUM_SQUARES {
        return None;
    }
    let east = CardinalDirection::East.adjacent(anchor, wrap)?;
    let north = CardinalDirection::North.adjacent(anchor, wrap)?;
    Some([
        anchor,
        east,
        north,
        CardinalDirection::North.adjacent(east, wrap)?,
    ])
}

impl AccessPayload for Earthquake {
    fn source(self, _: &GameState) -> Option<crate::cards::CardId> {
        Some(self.zone.card())
    }

    fn player(self) -> PlayerId {
        self.player
    }

    fn actions(self, state: &GameState, _: PlayerId, mut offer: impl FnMut(Action)) {
        let terrain = state.terrain_masks();
        for anchor in 0..NUM_SQUARES as u8 {
            let Some(area) = area(anchor, terrain.wrap) else {
                continue;
            };
            let sites = area.map(|square| state.sites[usize::from(square)]);
            if sites.iter().all(Option::is_none) {
                continue;
            }
            let movable = sites.map(|site| {
                site.is_some_and(|site| crate::movement::site::site_can_move(state, &site))
            });
            for &order in SlotOrder::all(area.len()) {
                let can_rearrange = order.as_slice().iter().copied().enumerate().all(|(from, to)| {
                    let to = usize::from(to);
                    from == to || (movable[from] && movable[to])
                });
                let destination = |sq| area.iter().position(|&at| at == sq)
                    .map_or(sq, |i| area[usize::from(order.as_slice()[i])]);
                let still = order.as_slice().iter().copied().enumerate().all(|(from, to)| from == usize::from(to));
                // A rearrangement that would strand Edge of the World fails, but
                // the burrowing still happens. Leaving the sites alone always works.
                if can_rearrange && (still || crate::movement::site::preserves_void(state, terrain, terrain.void, destination)) {
                    offer(Action::ChooseSites { sites: SiteSelection::Permutation { anchor, order } });
                }
            }
        }
    }
}

pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    card: crate::cards::CardId,
    player: PlayerId,
    zone: FinalZone,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if TRACE {
        trace.push(TraceHit {
            card,
            controller: player,
            hook_kind: HookKind::Cast,
        });
    }
    #[cfg(feature = "serde")]
    crate::ecs::snapshot::cast_route(card, "Native", "earthquake::respond");
    if state.sites.iter().any(Option::is_some) {
        // The player may rearrange nothing, so there is always an answer.
        state.earthquake = Some(AccessPrompt::new(state, Earthquake { player, zone }));
    } else {
        check_state_based_with::<TRACE, R>(state, registry, trace);
        zone.after_deaths(state);
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let pending = state
        .earthquake
        .as_ref()
        .expect("pending Earthquake")
        .payload();
    AccessPrompt::complete(
        &mut state.earthquake,
        player,
        action,
        "illegal Earthquake choice",
    )?;
    let Action::ChooseSites { sites: SiteSelection::Permutation { anchor, order } } = action else {
        unreachable!("accepted Earthquake choice");
    };
    let area = area(anchor, state.edges_connected()).expect("offered two-by-two area");
    let mut destinations = [None; NUM_SQUARES];
    for (index, to) in order.as_slice().iter().copied().enumerate() {
        if index != usize::from(to) {
            destinations[usize::from(area[index])] = Some(area[usize::from(to)]);
        }
    }
    crate::movement::site::rearrange::<TRACE>(state, &destinations, pending.player, trace);
    if state.phase != Phase::Over {
        state.refresh_ongoing_effects();
        let Some(crate::generated_rule_permissions::SpellSequence::RearrangeTwoByTwo{burrow})=pending.zone.card().spell_sequence() else {unreachable!("generated rearrangement")};
        let land = state.terrain_masks().land;
        let squares = area
            .into_iter()
            .fold(0, |squares, square| squares | bit(square));
        if burrow {crate::movement::subsurface::occupants::<TRACE>(
            state,
            pending.player,
            land & squares,
            Region::Underground,
            Default::default(),
            trace,
        );}
        check_state_based_with::<TRACE, R>(state, registry, trace);
    }
    pending.zone.after_deaths(state);
    Ok(())
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(prompt) = state.earthquake.take() {
        prompt.payload().zone.transfer(state);
    }
}
