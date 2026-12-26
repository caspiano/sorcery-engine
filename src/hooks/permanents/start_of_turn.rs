use crate::{ecs::geometry, grid::{Loc, adjacent_mask, bit, nearby_mask}, state::{GameState, Unit}};

pub(crate) fn destinations(state: &GameState, unit: &Unit, diagonal: bool)
    -> smallvec::SmallVec<[Loc; 4]>
{
    let terrain = state.terrain_masks();
    let mask = if diagonal { nearby_mask(unit.sq, terrain.wrap) & !bit(unit.sq) }
        else { adjacent_mask(unit.sq, terrain.wrap) };
    geometry::squares(mask).map(|sq| Loc { sq, region: unit.region })
        .filter(|&dest| geometry::may_force_to(state, unit, dest, terrain))
        .collect()
}

pub(crate) fn kill_other_minions(state: &mut GameState, mover: u16, at: Loc) {
    let victims: smallvec::SmallVec<[u16; 4]> = state.units.iter()
        .filter(|u| !u.is_avatar && u.id != mover && geometry::occupies(state, u, at))
        .map(|u| u.id).collect();
    for id in victims {
        crate::effects::kill_unit_id(state, id);
    }
}
