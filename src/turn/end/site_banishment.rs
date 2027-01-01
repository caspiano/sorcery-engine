//! Non-targeted banishment leaves a void. No destruction or rubble triggers.
use super::{Action, Choice, GameState};
use crate::{
    ecs::geometry::{locations, occupied_squares},
    grid::{adjacent_area, bit},
};
pub(super) fn choices(state: &GameState, id: u16) -> smallvec::SmallVec<[Choice; 4]> {
    let mut choices = smallvec::SmallVec::new();
    let Some(i) = state.unit_index(id) else {
        return choices;
    };
    let source = &state.units[i];
    let Some(crate::generated_rule_permissions::EndSiteRemoval::MayBanishAdjacent { except_avatar }) = source.card.end_site_removal() else { return choices };
    let adjacent =
        locations(state, source).fold(0, |m, l| m | adjacent_area(l.sq, state.edges_connected()));
    let forbidden = state
        .units
        .iter()
        .filter(|u| except_avatar && u.is_avatar)
        .fold(0, |m, u| m | occupied_squares(u));
    for site in state.sites.iter().flatten() {
        if adjacent & !forbidden & bit(site.sq) != 0 {
            choices.push(Choice::Reply(Action::ChooseSquare {
                sq: Some(site.sq),
            }));
        }
    }
    choices.push(Choice::Reply(Action::ChooseSquare { sq: None }));
    choices
}
pub(super) fn resolve(state: &mut GameState, sq: u8) {
    let site = state.sites[sq as usize].take().expect("validated site");
    if let Some((card,owner))=site.foundation.and_then(|base|base.physical){
        state.players[owner as usize].banished.push(card);
    }
    state.players[site.owner as usize]
        .banished
        .push(site.physical_card());

    // Settlement banishes minions without Voidwalk.
    let sites = crate::ecs::geometry::site_squares(state);
    for unit in state.units.iter_mut().filter(|unit| occupied_squares(unit) & bit(sq) != 0) {
        crate::ecs::geometry::settle_over_void(unit, sites);
    }
    for artifact in state.artifacts.iter_mut().filter(|artifact| artifact.sq == sq) {
        artifact.region = crate::grid::Region::Void;
    }
}
