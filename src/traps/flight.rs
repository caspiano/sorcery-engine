//! Shortest routes for a unit flung by Springstem Meadow.

use crate::cards::Keywords;
use crate::ecs::geometry;
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit};
use crate::engine::Action;
use crate::grid::{Loc, NUM_SQUARES, Region, TerrainMasks, bit, nearby_mask};
use crate::movement::{CrossingWalls, ForcedMoves, protected_from_forced_move};
use crate::movement::spell::{AfterFire, AfterFireTail};
use crate::stackvec::StackVec;
use crate::state::{GameState, Phase, PlayerId, Site, UNIT_CAPACITY, Unit};

const MAX_STEPS: usize = NUM_SQUARES - 1;

/// Squares in order, excluding the origin. Zero terminates the one-based encoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize, serde::Deserialize))]
pub struct FlightPath([u8; MAX_STEPS]);

impl FlightPath {
    pub fn from_squares(squares: &[u8]) -> Option<Self> {
        if squares.is_empty() || squares.len() > MAX_STEPS {
            return None;
        }
        let mut path = Self([0; MAX_STEPS]);
        for (index, &sq) in squares.iter().enumerate() {
            if usize::from(sq) >= NUM_SQUARES {
                return None;
            }
            path.0[index] = sq + 1;
        }
        Some(path)
    }
}

pub(crate) fn offer(state: &GameState, site: &Site, diagonal:bool, mut add: impl FnMut(Action)) {
    let terrain = state.terrain_masks();
    let candidates =
        (if diagonal { nearby_mask(site.sq, terrain.wrap) }else{crate::grid::adjacent_mask(site.sq,terrain.wrap)}) & terrain.locations(Region::Surface) & !bit(site.sq);
    let mut any = false;
    for unit in &state.units {
        if !geometry::occupies(state, unit, surface(site.sq))
            || unit.marked_for_death
            || unit.cage().is_some()
            || protected_from_forced_move(state, site.controller, unit)
        {
            continue;
        }
        for landing in geometry::squares(candidates) {
            let mut paths = Vec::new();
            shortest_paths(state, terrain, unit, site.sq, landing, |path| {
                paths.push(path)
            });
            if paths.is_empty() {
                continue;
            }
            any = true;
            if paths.len() == 1 {
                add(Action::SpringTrap {
                    sq: site.sq,
                    target_sq: Some(landing),
                    target_unit: Some(unit.id),
                });
            } else {
                for path in paths {
                    add(Action::SpringTrapAlong {
                        sq: site.sq,
                        target_sq: landing,
                        target_unit: unit.id,
                        path,
                    });
                }
            }
        }
    }
    if !any {
        add(Action::SpringTrap {
            sq: site.sq,
            target_sq: None,
            target_unit: None,
        });
    }
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn anchor(sq: u8, terrain: TerrainMasks) -> Loc {
    if terrain.void & bit(sq) != 0 {
        Loc {
            sq,
            region: Region::Void,
        }
    } else {
        surface(sq)
    }
}

fn legal_edge(state: &GameState, terrain: TerrainMasks, unit: &Unit, from: Loc, to: Loc) -> bool {
    from.sq != to.sq
        && nearby_mask(from.sq, terrain.wrap) & bit(to.sq) != 0
        && (to.region != Region::Void
            || (unit.footprint.is_some() && state.unit_keywords(unit).has(Keywords::VOIDWALK)))
        // The footprint stays on the surface where it overlaps sites even
        // when its physical anchor is in the Void.
        && geometry::may_fly_to(state, &geometry::at_anchor(unit, from), surface(to.sq), terrain)
}

fn shortest_paths(
    state: &GameState,
    terrain: TerrainMasks,
    unit: &Unit,
    source: u8,
    landing: u8,
    mut offer: impl FnMut(FlightPath),
) {
    let destination = geometry::translated_square(source, landing, unit.sq);
    let anchors = terrain.locations(Region::Surface) | terrain.void;
    if destination == unit.sq
        || !geometry::occupies(
            state,
            &geometry::at_anchor(unit, anchor(destination, terrain)),
            surface(landing),
        )
    {
        return;
    }

    // Search backwards from the destination. Entry restrictions can make an edge one-way.
    let mut distance = [u8::MAX; NUM_SQUARES];
    distance[usize::from(destination)] = 0;
    let mut frontier = StackVec::<u8, NUM_SQUARES>::new();
    frontier.push(destination);
    let mut index = 0;
    while let Some(&to) = frontier.get(index) {
        index += 1;
        let next_distance = distance[usize::from(to)] + 1;
        if next_distance > distance[usize::from(unit.sq)] {
            break;
        }
        for from in geometry::squares(nearby_mask(to, terrain.wrap) & anchors & !bit(to)) {
            if distance[usize::from(from)] == u8::MAX
                && legal_edge(
                    state,
                    terrain,
                    unit,
                    anchor(from, terrain),
                    anchor(to, terrain),
                )
            {
                distance[usize::from(from)] = next_distance;
                frontier.push(from);
            }
        }
    }
    if distance[usize::from(unit.sq)] != u8::MAX {
        enumerate(
            state,
            terrain,
            unit,
            unit.sq,
            &distance,
            &mut StackVec::new(),
            &mut offer,
        );
    }
}

fn enumerate(
    state: &GameState,
    terrain: TerrainMasks,
    unit: &Unit,
    from: u8,
    distances: &[u8; NUM_SQUARES],
    path: &mut StackVec<u8, MAX_STEPS>,
    offer: &mut impl FnMut(FlightPath),
) {
    let distance = distances[usize::from(from)];
    if distance == 0 {
        offer(FlightPath::from_squares(path).expect("nonempty shortest flight path"));
        return;
    }
    for to in geometry::squares(nearby_mask(from, terrain.wrap)) {
        if distances[usize::from(to)] == distance - 1
            && legal_edge(
                state,
                terrain,
                unit,
                anchor(from, terrain),
                anchor(to, terrain),
            )
        {
            path.push(to);
            enumerate(state, terrain, unit, to, distances, path, offer);
            path.pop();
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Flight {
    mover: u16,
    player: PlayerId,
    previous: Loc,
    path: FlightPath,
    next: u8,
}

pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: &EffectCtx,
    selected: Option<FlightPath>,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let (Some(id), Some(landing)) = (ctx.target_unit, ctx.target_sq) else {
        crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
        return;
    };
    let Some(slot) = state.unit_index(id) else {
        crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
        return;
    };
    let mover = state.units[slot];
    let path = selected.or_else(|| {
        let mut unique = None;
        let mut tied = false;
        shortest_paths(
            state,
            state.terrain_masks(),
            &mover,
            ctx.sq,
            landing,
            |path| {
                tied |= unique.replace(path).is_some();
            },
        );
        unique.filter(|_| !tied)
    });
    if let Some(path) = path {
        Flight {
            mover: id,
            player: ctx.controller,
            previous: Loc {
                sq: mover.sq,
                region: mover.region,
            },
            path,
            next: 0,
        }
        .advance::<TRACE, R>(state, registry, trace);
    } else {
        crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
    }
}

impl Flight {
    fn next_square(self, state: &GameState) -> Option<Loc> {
        self.path
            .0
            .get(usize::from(self.next))
            .and_then(|v| v.checked_sub(1))
            .map(|sq| anchor(sq, state.terrain_masks()))
    }

    fn eligible(self, state: &GameState, to: Loc) -> Option<usize> {
        let slot = state.unit_index(self.mover)?;
        let mover = &state.units[slot];
        (state.phase != Phase::Over
            && !mover.marked_for_death
            && mover.cage().is_none()
            && (Loc {
                sq: mover.sq,
                region: mover.region,
            }) == self.previous
            && !protected_from_forced_move(state, self.player, mover)
            && legal_edge(state, state.terrain_masks(), mover, self.previous, to))
        .then_some(slot)
    }

    pub(crate) fn will_continue(self, state: &GameState) -> bool {
        self.next_square(state)
            .is_some_and(|to| self.eligible(state, to).is_some())
    }

    pub(crate) fn advance<const TRACE: bool, R: ScriptRegistry>(
        mut self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let Some(to) = self.next_square(state) else {
            return;
        };
        let Some(slot) = self.eligible(state, to) else {
            crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
            return;
        };
        let mover = state.units[slot];
        let terrain = state.terrain_masks();
        detach_riders(state, mover, to, terrain);
        let live = (1u64 << state.units.len()) - 1;
        let carrying = state.realm.with_riders(1 << slot, live);
        let mut before = StackVec::<Unit, UNIT_CAPACITY>::new();
        for (index, &unit) in state.units.iter().enumerate() {
            if carrying & (1 << index) != 0 {
                before.push(unit);
            }
        }
        let walls = CrossingWalls::for_flight(state, terrain.wrap);
        state.relocate_unit(slot, to.sq, to.region, false);
        let mut moves = ForcedMoves::new();
        for unit in before.as_slice() {
            let after = &state.units[state.unit_index(unit.id).expect("moving unit")];
            let to = Loc {
                sq: after.sq,
                region: after.region,
            };
            if (unit.sq, unit.region) != (to.sq, to.region) {
                moves.push((*unit, to));
            }
        }
        let crossings = walls.batch(&moves);
        self.next += 1;
        self.previous = to;
        AfterFire::crossed::<TRACE, R>(
            moves,
            Some(AfterFireTail::Flight(self)),
            crossings,
            false,
            state,
            registry,
            trace,
        );
    }
}

fn detach_riders(state: &mut GameState, mover: Unit, to: Loc, terrain: TerrainMasks) {
    let mut carriers = StackVec::<u16, UNIT_CAPACITY>::new();
    carriers.push(mover.id);
    while let Some(id) = carriers.pop() {
        for slot in 0..state.units.len() {
            let rider = state.units[slot];
            if rider.carried_by != Some(id) {
                continue;
            }
            let dest = anchor(
                geometry::translated_square(mover.sq, to.sq, rider.sq),
                terrain,
            );
            if (dest.region == Region::Void && !state.unit_keywords(&rider).has(Keywords::VOIDWALK))
                || !geometry::may_fly_to(state, &rider, dest, terrain)
            {
                state.units[slot].carried_by = None;
            } else {
                carriers.push(rider.id);
            }
        }
    }
}
