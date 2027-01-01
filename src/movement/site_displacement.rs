//! One-step lures, pushes and flights from site effects.

use crate::ecs::geometry;
use crate::effects::{ScriptRegistry, TraceHit};
use crate::grid::{CardinalDirection, Loc, NUM_SQUARES, Region, TerrainMasks, adjacent_mask, bit};
use crate::movement::{CrossingWalls, PushSource, push_units};
use crate::movement::spell::AfterFire;
use crate::slots::Slots;
use crate::state::{GameState, PlayerId, Unit};

/// A lure uses the unit's own step. Any adjacent portion can take it,
/// including one beside a site already occupied by a different portion.
pub(crate) fn lure_steps(
    state: &GameState, unit: &Unit, site: u8,
) -> smallvec::SmallVec<[Loc; 4]> {
    if state.unit_ignores_site_abilities(unit) { return smallvec::SmallVec::new(); }
    let terrain = state.terrain_masks();
    let mut steps = smallvec::SmallVec::new();
    for (_, to) in steps_to_site(state, unit, terrain, site, adjacent_mask(site, terrain.wrap), None) {
        // The walk asks for a pseudopod's origin if several reach the same destination.
        if !steps.contains(&to) { steps.push(to); }
    }
    steps
}

/// Pair each eligible physical origin with the anchor after a complete
/// step. A site can lure to either level. Call of the Sea uses the surface.
pub(super) fn steps_to_site(
    state: &GameState, unit: &Unit, terrain: TerrainMasks, site: u8, adjacent: u32, level: Option<Region>,
) -> smallvec::SmallVec<[(Loc, Loc); 4]> {
    let mut steps = smallvec::SmallVec::new();
    if unit.is_avatar || unit.is_disabled() || geometry::occupied_squares(unit) & adjacent == 0 {
        return steps;
    }
    for to in super::steps_from(state, unit, terrain) {
        let mut visit = |from: Loc, dest: Loc| {
            if dest.sq == site && adjacent & bit(from.sq) != 0
                && level.is_none_or(|region| from.region == region && dest.region == region)
                && geometry::locations_share_region(state, from, dest)
            {
                steps.push((from, to));
            }
        };
        if geometry::expands(unit) {
            if to.sq == site {
                for from in super::step_origins(state, unit, to, false) { visit(from, to); }
            }
        } else {
            for (from, dest) in geometry::translated_parts(unit, to, terrain) { visit(from, dest); }
        }
    }
    steps
}

/// Every square `actor` can push `unit` to in one step. None for a unit that is wholly in the void. A growing unit
/// is pushed from its anchor, so that one counts.
pub(crate) fn push_destinations<'a>(
    state: &'a GameState, actor: PlayerId, unit: &'a Unit, terrain: crate::grid::TerrainMasks,
) -> impl Iterator<Item = u8> + 'a {
    let in_void = unit.region == Region::Void
        && (geometry::expands(unit) || geometry::locations(state, unit).all(|at| at.region == Region::Void));
    let adjacent = if in_void || !PushSource::Site(actor).can_move(state, unit) {
        0
    } else {
        if geometry::expands(unit) {
            geometry::locations(state, unit).filter(|at| at.region == unit.region)
                .fold(0, |mask, at| mask | adjacent_mask(at.sq, terrain.wrap))
        } else {
            adjacent_mask(unit.sq, terrain.wrap)
        }
    };
    geometry::squares(adjacent).filter(move |&sq| {
        crate::movement::forced::step_legal(state, unit, Loc { sq, region: unit.region }, terrain)
    })
}

/// Push the selected units together, one step from each square with a destination, then settle
/// departures, crossings, arrivals and deaths through the shared grouped-push pipeline.
pub(crate) fn push_together<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    actor: PlayerId,
    destinations: &[Option<u8>; NUM_SQUARES],
    selected: Slots,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let walls = CrossingWalls::capture(state, state.edges_connected());
    let moves = push_units(state, PushSource::Site(actor), |unit| destinations[usize::from(unit.sq)], selected);
    AfterFire::pushed::<TRACE, R>(moves, walls, None, state, registry, trace);
}

/// Push one unit one step.
pub(crate) fn push_unit<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    actor: PlayerId,
    unit_id: u16,
    to: u8,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let Some(index) = state.unit_index(unit_id) else { return };
    if geometry::expands(&state.units[index]) {
        use super::forced::{ForcedMovement, Leg, Tail};
        let dest = Loc { sq: to, region: state.units[index].region };
        let leg = Leg::along(state, unit_id, &[dest]);
        ForcedMovement::new(actor, leg, Tail::None).run::<TRACE, R>(state, registry, trace);
        return;
    }
    let mut destinations = [None; NUM_SQUARES];
    destinations[usize::from(state.units[index].sq)] = Some(to);
    push_together::<TRACE, R>(state, actor, &destinations, Slots::from_iter([index]), registry, trace);
}

/// Mudslide: every unit at a land site in column `col` slides one step west or east.
pub(crate) fn slide_column<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    actor: PlayerId,
    col: u8,
    east: bool,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    slide_after::<TRACE, R>(state, actor, col, east, None, registry, trace);
}

pub(super) fn slide_after<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState, actor: PlayerId, col: u8, east: bool, after: Option<u16>,
    registry: &R, trace: &mut Vec<TraceHit>,
) {
    let terrain = state.terrain_masks();
    let direction = if east { CardinalDirection::East } else { CardinalDirection::West };
    let column = (0..crate::grid::GRID_H)
        .fold(0, |mask, y| mask | bit(crate::grid::sq_of(usize::from(col), y)));
    let affected = terrain.land & column;
    let destinations = std::array::from_fn(|sq| direction.adjacent(sq as u8, terrain.wrap));
    if (super::spell::Push::Column { col, east }).declare(state, actor, &destinations, after) {
        return;
    }
    let selected = Slots::of(&state.units, |unit| {
        let footprint = if geometry::expands(unit) { bit(unit.sq) } else { geometry::occupied_squares(unit) };
        footprint & affected != 0
    });
    push_together::<TRACE, R>(state, actor, &destinations, selected, registry, trace);
}

/// Fly the portion atop the site to a nearby surface. The action carries
/// the resulting anchor so all parts move together in the same direction.
pub(crate) fn fly_destinations(state: &GameState, actor: PlayerId, unit: &Unit, site_sq: u8) -> Vec<u8> {
    if !geometry::occupies(state, unit, Loc { sq: site_sq, region: Region::Surface })
        || !PushSource::Site(actor).can_move(state, unit)
    {
        return Vec::new();
    }
    let terrain = state.terrain_masks();
    let near = crate::grid::nearby_mask(site_sq, terrain.wrap) & !bit(site_sq);
    geometry::squares(near)
        .filter(|&sq| state.sites[usize::from(sq)].is_some())
        .filter_map(|sq| {
            let anchor = if geometry::expands(unit) { sq } else {
                geometry::translated_square(site_sq, sq, unit.sq)
            };
            let to = geometry::same_level(unit, anchor, terrain);
            geometry::may_fly_to(state, unit, to, terrain).then_some(anchor)
        })
        .collect()
}

/// Fly one unit to `to`, then settle its departure and arrival.
pub(crate) fn fly_unit<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    unit_id: u16,
    to: u8,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let Some(index) = state.unit_index(unit_id) else { return };
    let to = geometry::same_level(&state.units[index], to, state.terrain_masks());
    let moves = crate::catalog::cage::teleport_unit_with_moves(state, index, to);
    crate::catalog::cage::Arrivals::new(moves).resume::<TRACE, R>(state, registry, trace);
}
