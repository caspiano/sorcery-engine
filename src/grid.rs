//! 4x5 Sorcery realm represented as a 20-bit u32 bitboard with compile-time adjacency LUTs
//! (both standard planar and Magellan Globe torus-wrapped) plus zero-allocation region-aware BFS.

use crate::cards::Keywords;

pub const GRID_W: usize = 5;
pub const GRID_H: usize = 4;
pub const NUM_SQUARES: usize = GRID_W * GRID_H; // 20
pub const ALL_SQUARES_MASK: u32 = (1 << NUM_SQUARES) - 1;

/// A direction on the board, the same for both players.
///
/// Squares count from the southwest corner, five to a row: `sq = row * 5 + column`.
/// Seat 0 starts on the south edge and faces north. Seat 1 starts on the north
/// edge and faces south.
///
/// ```
/// use sorcery_engine::grid::CardinalDirection;
/// // Seat 0's Avatar starts on square 2.
/// let from_home = |direction: CardinalDirection| direction.adjacent(2, false);
/// assert_eq!(from_home(CardinalDirection::East), Some(3));
/// assert_eq!(from_home(CardinalDirection::West), Some(1));
/// assert_eq!(from_home(CardinalDirection::North), Some(7));
/// assert_eq!(from_home(CardinalDirection::South), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "variant", content = "fields"))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum CardinalDirection {
    /// One column over, `sq + 1`.
    East,
    /// One column back, `sq - 1`.
    West,
    /// One row over, `sq + 5`. Seat 0 faces this way.
    North,
    /// One row back, `sq - 5`. Seat 1 faces this way.
    South,
}

impl CardinalDirection {
    pub const ALL: [Self; 4] = [Self::East, Self::West, Self::North, Self::South];

    fn offset(self) -> (isize, isize) {
        match self {
            Self::East => (1, 0),
            Self::West => (-1, 0),
            Self::North => (0, 1),
            Self::South => (0, -1),
        }
    }

    pub(crate) fn step(self, sq: u8, distance: isize) -> Option<u8> {
        let (x, y) = xy_of(sq);
        let (dx, dy) = self.offset();
        let x = x.checked_add_signed(dx * distance)?;
        let y = y.checked_add_signed(dy * distance)?;
        (x < GRID_W && y < GRID_H).then(|| sq_of(x, y))
    }

    /// Find the square in this direction, wrapping when the realm's edges are connected.
    pub fn adjacent(self, sq: u8, wrap: bool) -> Option<u8> {
        self.adjacent_vwrap(sq, wrap, false)
    }

    /// Find the square in this direction, supporting full torus wrap or vertical-only wrap.
    pub fn adjacent_vwrap(self, sq: u8, wrap: bool, vwrap: bool) -> Option<u8> {
        if !wrap && !vwrap {
            return self.step(sq, 1);
        }
        let (x, y) = xy_of(sq);
        let (dx, dy) = self.offset();
        let nx = if wrap {
            (x as isize + dx).rem_euclid(GRID_W as isize) as usize
        } else {
            let nx = x.checked_add_signed(dx)?;
            if nx >= GRID_W {
                return None;
            }
            nx
        };
        let ny = (y as isize + dy).rem_euclid(GRID_H as isize) as usize;
        Some(sq_of(nx, ny))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "variant", content = "fields"))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum Region {
    Surface = 0,
    Underground = 1,
    Underwater = 2,
    Void = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Loc {
    pub sq: u8,
    pub region: Region,
}

#[inline(always)]
pub const fn sq_of(x: usize, y: usize) -> u8 {
    (y * GRID_W + x) as u8
}

#[inline(always)]
pub const fn xy_of(sq: u8) -> (usize, usize) {
    ((sq as usize) % GRID_W, (sq as usize) / GRID_W)
}

#[inline(always)]
pub const fn bit(sq: u8) -> u32 {
    1u32 << sq
}

#[inline(always)]
pub const fn chebyshev(a: u8, b: u8) -> u8 {
    let (ax, ay) = xy_of(a);
    let (bx, by) = xy_of(b);
    let dx = ax.abs_diff(bx);
    let dy = ay.abs_diff(by);
    (if dx > dy { dx } else { dy }) as u8
}

#[inline(always)]
pub const fn manhattan(a: u8, b: u8) -> u8 {
    let (ax, ay) = xy_of(a);
    let (bx, by) = xy_of(b);
    (ax.abs_diff(bx) + ay.abs_diff(by)) as u8
}

/// Steps between squares, using the shorter way round when the edges are connected.
pub const fn steps_between(a: u8, b: u8, wrap: bool) -> usize {
    let (ax, ay) = xy_of(a);
    let (bx, by) = xy_of(b);
    let (dx, dy) = (ax.abs_diff(bx), ay.abs_diff(by));
    if !wrap {
        return dx + dy;
    }
    (if GRID_W - dx < dx { GRID_W - dx } else { dx }) + if GRID_H - dy < dy { GRID_H - dy } else { dy }
}

const fn build_adj(diag: bool, wrap: bool, vwrap: bool) -> [u32; NUM_SQUARES] {
    let mut table = [0u32; NUM_SQUARES];
    let mut sq = 0;
    while sq < NUM_SQUARES {
        let x = (sq % GRID_W) as isize;
        let y = (sq / GRID_W) as isize;
        let mut mask = 0u32;
        let mut dy: isize = -1;
        while dy <= 1 {
            let mut dx: isize = -1;
            while dx <= 1 {
                if dx != 0 || dy != 0 {
                    let is_diag = dx != 0 && dy != 0;
                    if diag || !is_diag {
                        let nx = x + dx;
                        let ny = y + dy;
                        let in_x = wrap || (nx >= 0 && nx < GRID_W as isize);
                        let in_y = wrap || vwrap || (ny >= 0 && ny < GRID_H as isize);
                        if in_x && in_y {
                            let wx = nx.rem_euclid(GRID_W as isize) as usize;
                            let wy = ny.rem_euclid(GRID_H as isize) as usize;
                            mask |= 1u32 << (wy * GRID_W + wx);
                        }
                    }
                }
                dx += 1;
            }
            dy += 1;
        }
        table[sq] = mask;
        sq += 1;
    }
    table
}

/// Orthogonal 4-neighbours (planar)
pub static ORTH_ADJ: [u32; NUM_SQUARES] = build_adj(false, false, false);
/// Orthogonal 4-neighbours (Magellan Globe torus-wrapped)
pub static ORTH_ADJ_WRAP: [u32; NUM_SQUARES] = build_adj(false, true, false);
/// Orthogonal 4-neighbours (top-bottom vertical-wrapped)
pub static ORTH_ADJ_VWRAP: [u32; NUM_SQUARES] = build_adj(false, false, true);
/// 8-neighbours (planar — Airborne diagonal steps & "nearby" excluding self)
pub static DIAG_ADJ: [u32; NUM_SQUARES] = build_adj(true, false, false);
/// 8-neighbours (Magellan Globe torus-wrapped)
pub static DIAG_ADJ_WRAP: [u32; NUM_SQUARES] = build_adj(true, true, false);
/// 8-neighbours (top-bottom vertical-wrapped)
pub static DIAG_ADJ_VWRAP: [u32; NUM_SQUARES] = build_adj(true, false, true);

/// Orthogonal neighbours only. Use for steps, borders and "other adjacent squares".
/// For the rules term "adjacent", use [`adjacent_area`].
#[inline(always)]
pub fn adjacent_mask(sq: u8, wrap: bool) -> u32 {
    if wrap { ORTH_ADJ_WRAP[sq as usize] } else { ORTH_ADJ[sq as usize] }
}

/// The bodies of water or spans of land containing one or more seed
/// squares. A seed outside the specified terrain contributes nothing.
pub(crate) fn connected_sites(sites: u32, seeds: u32, wrap: bool) -> u32 {
    within_steps(sites, seeds, wrap, NUM_SQUARES as u8)
}

// Breadth first from all starting squares. A gap in the region may
// require a detour even if the destination itself is in the region.
fn within_steps(sites: u32, seeds: u32, wrap: bool, steps: u8) -> u32 {
    let mut connected = seeds & sites;
    let mut frontier = connected;
    for _ in 0..steps {
        let mut next = 0;
        while frontier != 0 {
            next |= adjacent_mask(frontier.trailing_zeros() as u8, wrap);
            frontier &= frontier - 1;
        }
        frontier = next & sites & !connected;
        if frontier == 0 {
            break;
        }
        connected |= frontier;
    }
    connected
}

/// An adjacent square is the origin or an orthogonal neighbour. Excluding
/// another unit by identity must not exclude other units occupying the origin.
#[inline(always)]
pub fn adjacent_area(sq: u8, wrap: bool) -> u32 {
    adjacent_mask(sq, wrap) | bit(sq)
}

/// The origin plus orthogonal and diagonal neighbours.
#[inline(always)]
pub fn nearby_mask(sq: u8, wrap: bool) -> u32 {
    let adj = if wrap { DIAG_ADJ_WRAP[sq as usize] } else { DIAG_ADJ[sq as usize] };
    adj | bit(sq)
}

/// A square and the side of that square where a border is placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Border {
    pub square: u8,
    pub direction: CardinalDirection,
}

impl Border {
    pub(crate) fn squares(self, wrap: bool) -> Option<u32> {
        if self.square as usize >= NUM_SQUARES {
            return None;
        }
        let neighbor = self.direction.adjacent(self.square, wrap)?;
        Some(bit(self.square) | bit(neighbor))
    }
}

/// Undirected borders, stored at the south or west end of each edge. They include the realm's
/// outer borders, which matter to whoever can cross from one edge to the opposite one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BorderMask {
    north: u32,
    east: u32,
}

/// The square on the other side of a border, as if the realm's edges were connected.
fn across(square: u8, direction: CardinalDirection) -> u8 {
    direction.adjacent(square, true).expect("connected edges leave no outer border")
}

impl BorderMask {
    pub(crate) fn is_empty(self) -> bool {
        self.north | self.east == 0
    }

    fn union(self, other: Self) -> Self {
        Self {
            north: self.north | other.north,
            east: self.east | other.east,
        }
    }

    pub(crate) fn block(&mut self, square: u8, direction: CardinalDirection) {
        use CardinalDirection::{East, North, South, West};
        let neighbor = across(square, direction);
        match direction {
            North => self.north |= bit(square),
            South => self.north |= bit(neighbor),
            East => self.east |= bit(square),
            West => self.east |= bit(neighbor),
        }
    }

    /// An oversized mover already straddles a border when both of its
    /// ends are occupied before the step. Only newly crossed edges matter.
    pub(crate) fn exclude_internal(&mut self, occupied: u32) {
        use CardinalDirection::{East, North};
        for (edges, direction) in [(&mut self.north, North), (&mut self.east, East)] {
            let mut candidates = *edges & occupied;
            while candidates != 0 {
                let start = candidates.trailing_zeros() as u8;
                candidates &= candidates - 1;
                if occupied & bit(across(start, direction)) != 0 {
                    *edges &= !bit(start);
                }
            }
        }
    }

    /// Squares that `square` is cut off from, whether or not a step could reach them.
    pub(crate) fn blocked_from(self, square: u8) -> u32 {
        use CardinalDirection::{East, North, South, West};
        let blocked_axis = |edges, forward: CardinalDirection, back: CardinalDirection| {
            if edges == 0 {
                return 0;
            }
            let forward = if edges & bit(square) != 0 { bit(across(square, forward)) } else { 0 };
            forward | (bit(across(square, back)) & edges)
        };
        blocked_axis(self.north, North, South) | blocked_axis(self.east, East, West)
    }
}

/// The board's terrain, the same for every unit. Spans, bodies of water and any
/// other fact about the sites come from here. See `Passable` for one unit's view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TerrainMasks {
    pub land: u32,
    pub water: u32,
    pub void: u32,
    pub void_overlap: u32,
    pub three_power_entry_bans: u32,
    pub summon_bans: u32,
    pub ground_borders: BorderMask,
    pub air_borders: BorderMask,
    pub all_minions_burrow: bool,
    pub wrap: bool,
}

impl TerrainMasks {
    /// Codex, Step. Measuring distance stays in one region and ignores
    /// movement abilities, borders and entry restrictions.
    pub(crate) fn within_steps(self, region: Region, origins: u32, steps: u8) -> u32 {
        within_steps(self.locations(region), origins, self.wrap, steps)
    }

    pub(crate) fn locations(self, region: Region) -> u32 {
        match region {
            Region::Surface => self.land | self.water,
            Region::Underground => self.land,
            Region::Underwater => self.water,
            Region::Void => self.void,
        }
    }

    /// The steps open to one unit. `wrap` lets it cross the realm's edges by its own
    /// ability. `barred_outside` applies the power limit on sites it doesn't occupy yet.
    pub(crate) fn passable(mut self, wrap: bool, barred_outside: Option<u32>) -> Passable {
        self.wrap |= wrap;
        if let Some(occupied) = barred_outside {
            // A blocked site remains a site, so removing it from land or water
            // must not make it a Voidwalk destination.
            let blocked = self.three_power_entry_bans & !occupied;
            self.land &= !blocked;
            self.water &= !blocked;
            self.void_overlap &= !blocked;
        }
        Passable(self)
    }

    pub(crate) fn crossing_borders(
        self,
        airborne: bool,
        is_avatar: bool,
        low_power: bool,
    ) -> (BorderMask, BorderMask) {
        let air = if !is_avatar && (airborne || low_power) {
            self.air_borders
        } else {
            BorderMask::default()
        };
        let surface = if airborne { air } else { self.ground_borders.union(air) };
        (surface, air)
    }
}

/// Terrain narrowed to the steps one unit may take. Only the search for those steps can
/// read it: a site the unit can't enter still connects a span, and an edge it alone can
/// cross connects nothing.
#[derive(Clone, Copy)]
pub(crate) struct Passable(TerrainMasks);

/// Zero-allocation region-aware reachability BFS.
/// Returns 4 bitmasks `[surface, underground, underwater, void]` of all locations reachable
/// in `1..=max_steps` legal steps (respecting Airborne diagonals, ground borders,
/// Burrowing, Submerge, Voidwalk, vertical transitions, and Magellan Globe wraps).
/// Use `GameState::reachable_by` to apply restrictions that depend on effective power.
pub fn reachable_masks(
    terrain: TerrainMasks,
    start: Loc,
    kw: Keywords,
    is_avatar: bool,
    max_steps: u8,
) -> [u32; 4] {
    reachable_masks_with_rules(terrain.passable(false, None), start, kw, is_avatar, max_steps, StepRules::default())
}

#[derive(Clone, Copy, Default)]
pub(crate) struct StepRules {
    pub low_power: bool,
    pub vertical_wrap: bool,
    pub blocked_water_transitions: u32,
    /// A single as-if-adjacent step can cross regions but never borders.
    pub linked: Option<u32>,
}

pub(crate) fn reachable_masks_with_rules(
    Passable(terrain): Passable,
    start: Loc,
    kw: Keywords,
    is_avatar: bool,
    max_steps: u8,
    rules: StepRules,
) -> [u32; 4] {
    let StepRules { low_power, vertical_wrap: vwrap, blocked_water_transitions, linked } = rules;
    if max_steps == 0 || kw.has(Keywords::IMMOBILE) {
        return [0; 4];
    }
    let airborne = kw.has(Keywords::AIRBORNE);
    let (surface_borders, air_borders) = terrain.crossing_borders(airborne, is_avatar, low_power);
    let check_surface_borders = linked.is_none() && !surface_borders.is_empty();
    let check_air_borders = linked.is_none() && !air_borders.is_empty();
    let adjacent = |sq: usize, diagonal: bool| {
        if let Some(mask) = linked { mask }
        else if diagonal {
            if terrain.wrap { DIAG_ADJ_WRAP[sq] } else if vwrap { DIAG_ADJ_VWRAP[sq] } else { DIAG_ADJ[sq] }
        } else if terrain.wrap { ORTH_ADJ_WRAP[sq] } else if vwrap { ORTH_ADJ_VWRAP[sq] } else { ORTH_ADJ[sq] }
    };
    let burrowing = kw.has(Keywords::BURROWING) && !is_avatar;
    let submerge = kw.has(Keywords::SUBMERGE) && !is_avatar;
    let voidwalk = kw.has(Keywords::VOIDWALK) && !is_avatar;

    let mut visited = [0u32; 4];
    let mut frontier = [0u32; 4];
    visited[start.region as usize] |= bit(start.sq);
    frontier[start.region as usize] |= bit(start.sq);

    let sited = terrain.land | terrain.water;

    for _ in 0..max_steps {
        let mut next = [0u32; 4];

        // 1. From SURFACE
        let mut f = frontier[Region::Surface as usize];
        while f != 0 {
            let sq = f.trailing_zeros() as usize;
            f &= f - 1;
            let b = 1u32 << sq;
            let adj = adjacent(sq, airborne);
            let blocked = if check_surface_borders {
                surface_borders.blocked_from(sq as u8)
            } else {
                0
            };
            next[Region::Surface as usize] |= adj & sited & !blocked;
            if voidwalk {
                let blocked = if check_air_borders {
                    air_borders.blocked_from(sq as u8)
                } else {
                    0
                };
                next[Region::Void as usize] |= adj & terrain.void & !blocked;
                let overlap = adj & terrain.void_overlap;
                if burrowing {
                    next[Region::Underground as usize] |= overlap & terrain.land;
                }
                if submerge {
                    next[Region::Underwater as usize] |= overlap & terrain.water;
                }
            }
            // In-place vertical dive
            if linked.is_none() && burrowing && (b & terrain.land) != 0 {
                next[Region::Underground as usize] |= b;
            }
            if linked.is_none() && submerge && b & terrain.water & !blocked_water_transitions != 0 {
                next[Region::Underwater as usize] |= b;
            }
        }

        // Subsurface movement shares adjacency and void transitions. The
        // starting region controls lateral movement and access to the surface.
        for (region, lateral, blocked) in [
            (Region::Underground, burrowing, 0),
            (Region::Underwater, submerge, blocked_water_transitions),
        ] {
            let mut f = frontier[region as usize];
            while f != 0 {
                let sq = f.trailing_zeros() as usize;
                f &= f - 1;
                let b = 1u32 << sq;
                let adj = adjacent(sq, false);
                if lateral && burrowing {
                    next[Region::Underground as usize] |= adj & terrain.land;
                }
                if lateral && submerge {
                    next[Region::Underwater as usize] |= adj & terrain.water;
                }
                if voidwalk {
                    next[Region::Void as usize] |= adj & terrain.void;
                    let overlap = adj & terrain.void_overlap;
                    next[Region::Surface as usize] |= overlap;
                    if burrowing {
                        next[Region::Underground as usize] |= overlap & terrain.land;
                    }
                    if submerge {
                        next[Region::Underwater as usize] |= overlap & terrain.water;
                    }
                }
                if linked.is_none() {
                    next[Region::Surface as usize] |= b & sited & !blocked;
                }
            }
        }

        // 4. From VOID
        let mut f = frontier[Region::Void as usize];
        if voidwalk {
            // Each actual location on The Void is also part of the void region.
            f |= terrain.void_overlap & (frontier[0] | frontier[1] | frontier[2]);
        }
        while f != 0 {
            let sq = f.trailing_zeros() as usize;
            f &= f - 1;
            let adj = adjacent(sq, false);
            if voidwalk {
                let above_ground = if check_air_borders {
                    adj & !air_borders.blocked_from(sq as u8)
                } else {
                    adj
                };
                next[Region::Void as usize] |= above_ground & terrain.void;
                let surface_blocked = if check_surface_borders && (frontier[Region::Surface as usize] & (1 << sq) != 0)
                    && ((frontier[1] | frontier[2] | frontier[3]) & (1 << sq) == 0)
                {
                    surface_borders.blocked_from(sq as u8)
                } else {
                    0
                };
                next[Region::Surface as usize] |= above_ground & sited & !surface_blocked;
                if burrowing {
                    next[Region::Underground as usize] |= adj & terrain.land;
                }
                if submerge {
                    next[Region::Underwater as usize] |= adj & terrain.water;
                }
            }
        }

        let mut any = 0u32;
        for r in 0..4 {
            next[r] &= !visited[r];
            visited[r] |= next[r];
            frontier[r] = next[r];
            any |= next[r];
        }
        if any == 0 {
            break;
        }
    }

    // Exclude starting location itself
    visited[start.region as usize] &= !bit(start.sq);
    visited
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_area_includes_here_without_adding_a_zero_length_step() {
        for wrap in [false, true] {
            for from in 0..NUM_SQUARES as u8 {
                let (x, y) = xy_of(from);
                for to in 0..NUM_SQUARES as u8 {
                    let (tx, ty) = xy_of(to);
                    let dx = x.abs_diff(tx);
                    let dy = y.abs_diff(ty);
                    let dx = if wrap { dx.min(GRID_W - dx) } else { dx };
                    let dy = if wrap { dy.min(GRID_H - dy) } else { dy };
                    assert_eq!(adjacent_mask(from, wrap) & bit(to) != 0, dx + dy == 1);
                    assert_eq!(adjacent_area(from, wrap) & bit(to) != 0, dx + dy <= 1);
                    assert_eq!(nearby_mask(from, wrap) & bit(to) != 0, dx.max(dy) <= 1);
                }
            }
        }
    }

    #[test]
    fn borders_are_undirected_and_include_the_realms_edges() {
        for square in 0..NUM_SQUARES as u8 {
            for direction in CardinalDirection::ALL {
                let mut borders = BorderMask::default();
                borders.block(square, direction);
                let neighbor = direction.adjacent(square, true).unwrap();
                assert_eq!(borders.blocked_from(square), bit(neighbor));
                assert_eq!(borders.blocked_from(neighbor), bit(square));
            }
        }
    }
}
