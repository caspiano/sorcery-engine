//! A forced separation is legal. Voluntary steps may not increase the
//! number of steps to the controller's nearest occupied avatar location.
use super::{REGIONS, geometry};
use crate::grid::{Loc, TerrainMasks, bit};
use crate::state::{GameState, Unit};

fn follows(state: &GameState, unit: &Unit, voluntary:bool) -> bool {
    !unit.is_avatar && !unit.silenced && !unit.is_disabled()
        && crate::abilities_layer::cards(state,unit).into_iter()
            .any(|c| matches!(c.tether(),Some(crate::generated_rule_permissions::Tether::FollowAvatar {prevent_separation,..}) if !voluntary || prevent_separation))
}

pub(crate) fn limit(state: &GameState, unit: &Unit, terrain: TerrainMasks, masks: &mut [u32; 4]) {
    if !follows(state, unit,true) {
        return;
    }
    let Some(avatar) = state.avatar_of(unit.controller) else {
        return;
    };
    let mut goal = [0; 4];
    for loc in geometry::locations(state, avatar) {
        goal[loc.region as usize] |= bit(loc.sq);
    }
    let reached = |area: [u32; 4]| area.iter().zip(goal).any(|(a, b)| a & b != 0);
    let home = |at: Loc| goal[at.region as usize] & bit(at.sq) != 0;
    if home(Loc {
        sq: unit.sq,
        region: unit.region,
    }) {
        for (mask, area) in masks.iter_mut().zip(goal) {
            *mask &= area;
        }
        return;
    }
    // Distance uses the same terrain, borders and movement keywords as offers.
    let mut previous = [0; 4];
    for distance in 1..=crate::grid::NUM_SQUARES as u8 * 4 {
        let area = state.movement_masks(unit, terrain, distance);
        if area == previous {
            return;
        }
        previous = area;
        if !reached(area) {
            continue;
        }
        for region in REGIONS {
            let mask = &mut masks[region as usize];
            for sq in geometry::squares(*mask) {
                let at = Loc { sq, region };
                if !home(at)
                    && !reached(state.movement_masks(
                        &geometry::at_anchor(unit, at),
                        terrain,
                        distance,
                    ))
                {
                    *mask &= !bit(sq);
                }
            }
        }
        break;
    }
}

pub(crate) fn avatar_arrived(state: &mut GameState, id: u16) {
    let Some(i) = state.unit_index(id) else {
        return;
    };
    let avatar = state.units[i];
    if !avatar.is_avatar {
        return;
    }
    let to = Loc {
        sq: avatar.sq,
        region: avatar.region,
    };
    let followers: smallvec::SmallVec<[u16; 2]> = state
        .units
        .iter()
        .filter(|u| {
            u.controller == avatar.controller
                && follows(state, u,false)
                && !geometry::occupies(state, u, to)
                && !crate::movement::protected_from_forced_move(state, avatar.controller, u)
        })
        .map(|u| u.id)
        .collect();
    for follower in followers {
        if let Some(slot) = state.unit_index(follower) {
            let unit = &state.units[slot];
            if geometry::legal_placement(state, unit, to, state.terrain_masks()) {
                crate::effects::move_unit_to(state, follower, to.sq, to.region);
            }
        }
    }
}
