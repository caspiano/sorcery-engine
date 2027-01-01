//! Declaration and damage shapes for traps that deal a simultaneous hit group.

use crate::ecs::geometry;
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit, TrapDamage};
use crate::engine::Action;
use crate::grid::{CardinalDirection, Loc, NUM_SQUARES, Region, adjacent_area, bit};
use crate::damage::scripted as scripted_damage;
use crate::stackvec::StackVec;
use crate::state::{Artifact, GameState, PlayerId, Site, UNIT_CAPACITY};

fn subsurface(state: &GameState, sq: u8) -> Region {
    if state.terrain_masks().water & bit(sq) != 0 {
        Region::Underwater
    } else {
        Region::Underground
    }
}

pub(crate) fn sentinel<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    artifact: Artifact,
    controller: PlayerId,
    damage: i16,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if artifact.carried_by.is_some() {
        return;
    }
    let directions = [
        CardinalDirection::North,
        CardinalDirection::East,
        CardinalDirection::South,
        CardinalDirection::West,
    ];
    let direction = directions[usize::from(artifact.facing % 4)];
    let mut hits = StackVec::<(u16, i16), UNIT_CAPACITY>::new();
    if let Some(sq) = direction.adjacent(artifact.sq, state.edges_connected()) {
        let at = Loc {
            sq,
            region: artifact.region,
        };
        for unit in &state.units {
            if geometry::occupies(state, unit, at) {
                hits.push((unit.id, damage));
            }
        }
    }
    let source = EffectCtx {
        source_card: artifact.card,
        source_unit: None,
        controller,
        sq: artifact.sq,
        region: artifact.region,
        target_sq: None,
        target_unit: None,
    };
    scripted_damage::start_effect::<TRACE, R>(
        state,
        source,
        hits.iter().copied(),
        scripted_damage::Return::Sentinel(artifact.id),
        registry,
        trace,
    );
}

pub(crate) fn rotate_sentinel(state: &mut GameState, id: u16) {
    let realm = &mut state.realm;
    let forms = realm.animated_artifacts.iter_mut().map(|form| &mut form.artifact);
    if let Some(artifact) = realm.artifacts.iter_mut().chain(forms).find(|artifact| artifact.id == id) {
        artifact.facing = (artifact.facing + 1) % 4;
    }
}

impl TrapDamage {
    pub(crate) fn choices(self, state: &GameState, site: &Site, offer: &mut dyn FnMut(Action)) {
        let sq = site.sq;
        let spring = |target_unit| Action::SpringTrap {
            sq,
            target_sq: None,
            target_unit,
        };
        match self {
            Self::UnitHere(_) => {
                let mut present = false;
                for unit in &state.units {
                    if geometry::locations(state, unit)
                        .any(|at| at.sq == sq && at.region != Region::Void)
                    {
                        offer(spring(Some(unit.id)));
                        present = true;
                    }
                }
                if !present {
                    offer(spring(None));
                }
            }
            Self::AdjacentMinions(_) | Self::SurfaceMinions(_) => offer(spring(None)),
            Self::OtherAdjacentLocation(_) => {
                let area = adjacent_area(sq, state.edges_connected());
                let terrain = state.terrain_masks();
                let below = subsurface(state, sq);
                let below_sites = terrain.locations(below);
                let surface_sites = terrain.locations(Region::Surface);
                for target_sq in 0..NUM_SQUARES as u8 {
                    if area & bit(target_sq) == 0 {
                        continue;
                    }
                    let spring_at = |region| Action::SpringTrapAt {
                        sq,
                        target: Loc {
                            sq: target_sq,
                            region,
                        },
                    };
                    if target_sq != sq && surface_sites & bit(target_sq) != 0 {
                        offer(spring_at(Region::Surface));
                    }
                    if below_sites & bit(target_sq) != 0 {
                        offer(spring_at(below));
                    }
                }
            }
        }
    }

    pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        ctx: EffectCtx,
        action: Action,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let mut hits = StackVec::<(u16, i16), UNIT_CAPACITY>::new();
        match (self, action) {
            (Self::UnitHere(amount), Action::SpringTrap { target_unit, .. }) => {
                if let Some(id) = target_unit {
                    hits.push((id, amount));
                }
            }
            (Self::AdjacentMinions(amount), _) => {
                let area = adjacent_area(ctx.sq, state.edges_connected());
                let below = subsurface(state, ctx.sq);
                for unit in state.units.iter().filter(|unit| !unit.is_avatar) {
                    if geometry::locations(state, unit).any(|at| {
                        (at.region == Region::Surface || at.region == below)
                            && area & bit(at.sq) != 0
                    }) {
                        hits.push((unit.id, amount));
                    }
                }
            }
            (Self::SurfaceMinions(amount), _) => {
                for unit in state.units.iter().filter(|unit| !unit.is_avatar) {
                    if geometry::locations(state, unit).any(|at| at.region == Region::Surface) {
                        hits.push((unit.id, amount));
                    }
                }
            }
            (Self::OtherAdjacentLocation(amount), Action::SpringTrapAt { target, .. }) => {
                for unit in &state.units {
                    if geometry::occupies(state, unit, target) {
                        hits.push((unit.id, amount));
                    }
                }
            }
            _ => unreachable!("validated damage trap choice"),
        }
        scripted_damage::start_effect::<TRACE, R>(
            state,
            ctx,
            hits.iter().copied(),
            scripted_damage::Return::Settlement,
            registry,
            trace,
        );
    }
}
