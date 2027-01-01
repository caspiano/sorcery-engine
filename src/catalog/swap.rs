//! Declaration and simultaneous resolution of Swap.

use crate::ecs::{
    access::{AccessPayload, AccessPrompt},
    geometry,
    relocate::{SwapEnd, SwapMember},
};
use crate::effects::{HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, CastTarget, FootprintRotation, SwapTarget, check_state_based_with};
use crate::grid::{CardinalDirection, Loc, NUM_SQUARES, Region, TerrainMasks, bit};
use crate::stackvec::StackVec;
use crate::state::{GameState, PlayerId, UNIT_CAPACITY};
use crate::unit_magic::FinalZone;

#[derive(Clone, Copy)]
struct Selection {
    target: SwapTarget,
    member: SwapMember,
    at: Loc,
}

fn locate(
    card:crate::cards::CardId,
    state: &GameState,
    caster: u16,
    player: PlayerId,
    target: SwapTarget,
) -> Option<Selection> {
    let Some(crate::generated_rule_permissions::RelocationSpell::ExchangeLocations {minions,artifacts})=card.relocation() else {return None};
    if !match target {SwapTarget::Artifact(_)=>artifacts,SwapTarget::Minion{..}|SwapTarget::RotatedMinion{..}=>minions} {return None;}
    let (member, at) = match target {
        SwapTarget::Minion { unit_id, at, .. } | SwapTarget::RotatedMinion { unit_id, at, .. } => {
            let slot = state.unit_index(unit_id)?;
            let unit = &state.units[slot];
            if unit.is_avatar
                || unit.marked_for_death
                || !super::magic::can_target_unit_from(state, caster, player, card, unit)
                || !geometry::occupies(state, unit, at)
            {
                return None;
            }
            (SwapMember::Unit(slot), at)
        }
        SwapTarget::Artifact(id) => {
            let slot = state
                .artifacts
                .iter()
                .position(|artifact| artifact.id == id)?;
            let artifact = &state.artifacts[slot];
            if artifact
                .carried_by
                .and_then(|id| state.unit_index(id))
                .is_some_and(|slot| !state.sees_past_stealth(caster, player, &state.units[slot]))
            {
                return None;
            }
            (
                SwapMember::Artifact(slot),
                Loc {
                    sq: artifact.sq,
                    region: artifact.region,
                },
            )
        }
    };
    Some(Selection { target, member, at })
}

impl SwapTarget {
    /// The declared card by the type it has now. It can gain or lose the minion type between the
    /// cast and the resolution, and it's still the chosen object (Codex, Target and Animate).
    fn now(self, state: &GameState) -> Self {
        let (Self::Minion { unit_id: id, .. } | Self::RotatedMinion { unit_id: id, .. } | Self::Artifact(id)) = self;
        match (self, state.unit_index(id)) {
            (Self::Minion { .. }, None) if state.artifacts.iter().any(|artifact| artifact.id == id) => Self::Artifact(id),
            (Self::Artifact(_), Some(index)) => {
                let unit = &state.units[index];
                Self::Minion { unit_id: id, at: Loc { sq: unit.sq, region: unit.region }, placement: None }
            }
            _ => self,
        }
    }
}

fn may_pair(first: Selection, second: Selection) -> bool {
    first.member != second.member && first.at.region == second.at.region
}

fn in_region(state: &GameState, origin: Loc, selection: Selection) -> bool {
    geometry::regions_at(state, origin) & geometry::regions_at(state, selection.at) != 0
}

fn destination(
    state: &GameState,
    selection: Selection,
    dest: Loc,
    terrain: TerrainMasks,
) -> Option<Loc> {
    let (placement, rotation) = match selection.target {
        SwapTarget::Minion { placement, .. } => (placement, None),
        SwapTarget::RotatedMinion {
            placement,
            rotation,
            ..
        } => (Some(placement), Some(rotation)),
        SwapTarget::Artifact(_) => return Some(dest),
    };
    let SwapMember::Unit(slot) = selection.member else {
        unreachable!("minion selection")
    };
    let unit = &state.units[slot];
    if let Some(rotation) = rotation {
        return geometry::rotated_teleport_anchor(
            state,
            unit,
            selection.at,
            dest,
            rotation,
            terrain,
        )
        .filter(|&anchor| Some(anchor) == placement);
    }
    match (unit.footprint, placement) {
        (None, None) => geometry::legal_placement(state, unit, dest, terrain).then_some(dest),
        (Some(_), Some(anchor)) if usize::from(anchor.sq) < NUM_SQUARES => {
            let cover = geometry::at_anchor(unit, anchor);
            (terrain.locations(anchor.region) & bit(anchor.sq) != 0
                && anchor_region_compatible(unit.region, anchor.region)
                && geometry::legal_placement(state, unit, anchor, terrain)
                && geometry::occupies(state, &cover, dest))
            .then_some(anchor)
        }
        _ => None,
    }
}

fn anchor_region_compatible(before: Region, after: Region) -> bool {
    matches!(before, Region::Surface | Region::Void)
        == matches!(after, Region::Surface | Region::Void)
}

fn placements(
    state: &GameState,
    selection: Selection,
    dest: Loc,
    terrain: TerrainMasks,
) -> StackVec<SwapTarget, { NUM_SQUARES + 4 }> {
    let mut targets = StackVec::new();
    if let SwapTarget::Minion { unit_id, at, .. } = selection.target
        && let SwapMember::Unit(slot) = selection.member
        && let Some(footprint) = state.units[slot].footprint
    {
        let unit = &state.units[slot];
        let anchor = Loc {
            sq: unit.sq,
            region: unit.region,
        };
        let mut offer = |target| {
            if destination(
                state,
                Selection {
                    target,
                    ..selection
                },
                dest,
                terrain,
            )
            .is_some()
            {
                targets.push(target);
            }
        };
        for sq in 0..NUM_SQUARES as u8 {
            if geometry::square_mask(Some(footprint), sq) & bit(dest.sq) != 0 {
                offer(SwapTarget::Minion {
                    unit_id,
                    at,
                    placement: Some(geometry::portion_location(sq, anchor, terrain)),
                });
            }
        }
        for rotation in [
            FootprintRotation::Clockwise,
            FootprintRotation::HalfTurn,
            FootprintRotation::Counterclockwise,
        ] {
            if let Some(placement) =
                geometry::rotated_teleport_anchor(state, unit, at, dest, rotation, terrain)
            {
                targets.push(SwapTarget::RotatedMinion { unit_id, at, placement, rotation });
            }
        }
    } else if destination(state, selection, dest, terrain).is_some() {
        targets.push(selection.target);
    }
    targets
}

pub(crate) fn offer(
    card:crate::cards::CardId,
    state: &GameState,
    caster: u16,
    player: PlayerId,
    origin: Loc,
    mut push: impl FnMut(CastTarget),
) {
    let mut choices = StackVec::<Selection, { UNIT_CAPACITY * 4 + 16 }>::new();
    let mut accept = |target| {
        if let Some(selection) = locate(card,state, caster, player, target)
            && in_region(state, origin, selection)
        {
            choices.push(selection);
        }
    };
    for unit in &state.units {
        for at in geometry::locations(state, unit) {
            accept(SwapTarget::Minion {
                unit_id: unit.id,
                at,
                placement: None,
            });
        }
    }
    for artifact in &state.artifacts {
        accept(SwapTarget::Artifact(artifact.id));
    }

    let terrain = state.terrain_masks();
    for (index, &first) in choices.iter().enumerate() {
        for &second in &choices[index + 1..] {
            if !may_pair(first, second) {
                continue;
            }
            let first_placements = placements(state, first, second.at, terrain);
            if first_placements.is_empty() {
                continue;
            }
            let second_placements = placements(state, second, first.at, terrain);
            for &first in &first_placements {
                for &second in &second_placements {
                    push(CastTarget::Swap { first, second });
                }
            }
        }
    }
}

fn prepare(
    card:crate::cards::CardId,
    state: &GameState,
    caster: u16,
    player: PlayerId,
    origin: Loc,
    first: SwapTarget,
    second: SwapTarget,
) -> Option<[SwapEnd; 2]> {
    let first = locate(card,state, caster, player, first)?;
    let second = locate(card,state, caster, player, second)?;
    if !may_pair(first, second)
        || !in_region(state, origin, first)
        || !in_region(state, origin, second)
    {
        return None;
    }
    let terrain = state.terrain_masks();
    let end = |selection: Selection, dest| {
        Some(SwapEnd {
            member: selection.member,
            to: destination(state, selection, dest, terrain)?,
            rotation: match selection.target {
                SwapTarget::RotatedMinion { rotation, .. } => Some(rotation),
                _ => None,
            },
        })
    };
    Some([end(first, second.at)?, end(second, first.at)?])
}

pub(crate) fn valid(
    card:crate::cards::CardId,
    state: &GameState,
    caster: u16,
    player: PlayerId,
    origin: Loc,
    first: SwapTarget,
    second: SwapTarget,
) -> bool {
    prepare(card,state, caster, player, origin, first, second).is_some()
}

pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    caster: u16,
    ctx: crate::effects::EffectCtx,
    targets: [SwapTarget; 2],
    zone: FinalZone,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let [first, second] = targets.map(|target| target.now(state));
    let player = ctx.controller;
    let origin = Loc {
        sq: ctx.sq,
        region: ctx.region,
    };
    let Some(ends) = prepare(zone.card(), state, caster, player, origin, first, second) else {
        finish::<TRACE, R>(state, zone, registry, trace);
        return;
    };
    let mut prevented = false;
    for end in ends {
        if let SwapMember::Unit(slot) = end.member {
            let unit = state.units[slot];
            if unit.controller != player && unit.ward && !unit.is_disabled() {
                state.units[slot].ward = false;
                prevented = true;
            }
            prevented |= crate::movement::protected_from_forced_move(state, player, &unit);
        }
    }
    if prevented {
        finish::<TRACE, R>(state, zone, registry, trace);
        return;
    }
    let pending = SwapFacing {
        caster,
        player,
        origin,
        targets: [first, second],
        sentinels: ends.map(|end| {
            moving_artifact(state, end)
                .filter(|artifact| crate::casting::artifact::uses_facing(artifact.card))
                .map(|artifact| artifact.id)
        }),
        facings: [None; 2],
        zone,
    };
    pending.continue_swap::<TRACE, R>(state, registry, trace);
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct SwapFacing {
    caster: u16,
    player: PlayerId,
    origin: Loc,
    targets: [SwapTarget; 2],
    sentinels: [Option<u16>; 2],
    facings: [Option<CardinalDirection>; 2],
    zone: FinalZone,
}

impl AccessPayload for SwapFacing {
    fn player(self) -> PlayerId {
        self.player
    }

    fn actions(self, _: &GameState, _: PlayerId, mut offer: impl FnMut(Action)) {
        if let Some((_, artifact_id)) = self.next_sentinel() {
            for direction in CardinalDirection::ALL {
                offer(Action::ChooseFacing {
                    artifact_id,
                    direction,
                });
            }
        }
    }
}

impl SwapFacing {
    fn next_sentinel(self) -> Option<(usize, u16)> {
        self.sentinels
            .into_iter()
            .enumerate()
            .find_map(|(index, id)| {
                id.filter(|_| self.facings[index].is_none())
                    .map(|id| (index, id))
            })
    }

    fn continue_swap<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        if self.next_sentinel().is_some() {
            state.swap_facing = Some(AccessPrompt::new(state, self));
            return;
        }
        let [first, second] = self.targets;
        let Some(ends) = prepare(self.zone.card(),state, self.caster, self.player, self.origin, first, second)
        else {
            finish::<TRACE, R>(state, self.zone, registry, trace);
            return;
        };
        let artifacts = ends.map(|end| moving_artifact(state, end).copied());
        let facings = self
            .facings
            .map(|direction| direction.map(crate::casting::artifact::facing_index));
        if let Some(moved) = crate::ecs::relocate::swap_members(state, ends, facings) {
            if TRACE {
                for (end, artifact) in ends.into_iter().zip(artifacts) {
                    if let Some(artifact) = artifact {
                        trace.push(TraceHit {
                            card: artifact.card,
                            controller: self.player,
                            hook_kind: HookKind::ArtifactTeleport {
                                artifact: artifact.id,
                                to: end.to,
                            },
                        });
                    }
                }
            }
            crate::catalog::cage::Arrivals::new(moved).with_spell(self.zone)
                .resume::<TRACE, R>(state, registry, trace);
        } else {
            finish::<TRACE, R>(state, self.zone, registry, trace);
        }
    }
}

fn finish<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    zone: FinalZone,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    check_state_based_with::<TRACE, R>(state, registry, trace);
    zone.after_deaths(state);
}

fn moving_artifact(state: &GameState, end: SwapEnd) -> Option<&crate::state::Artifact> {
    let SwapMember::Artifact(slot) = end.member else {
        return None;
    };
    let artifact = &state.artifacts[slot];
    ((artifact.sq, artifact.region) != (end.to.sq, end.to.region)).then_some(artifact)
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let mut pending = state
        .swap_facing
        .as_ref()
        .expect("pending Swap facing")
        .payload();
    AccessPrompt::complete(
        &mut state.swap_facing,
        player,
        action,
        "illegal Swap facing choice",
    )?;
    let (index, _) = pending.next_sentinel().expect("accepted Swap facing");
    let Action::ChooseFacing { direction, .. } = action else {
        unreachable!("validated Swap facing action")
    };
    pending.facings[index] = Some(direction);
    pending.continue_swap::<TRACE, R>(state, registry, trace);
    Ok(())
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(pending) = state.swap_facing.take() {
        pending.payload().zone.transfer(state);
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;

    #[test]
    fn swap_rotation_preserves_the_legacy_target_archive_shape() {
        let legacy = serde_json::json!({
            "variant": "Minion",
            "fields": { "unit_id": 15, "at": {"sq": 7, "region": {"variant": "Surface"}}, "placement": null }
        });
        let target = serde_json::from_value::<SwapTarget>(legacy.clone()).unwrap();
        assert_eq!(
            target,
            SwapTarget::Minion {
                unit_id: 15,
                at: Loc {
                    sq: 7,
                    region: Region::Surface
                },
                placement: None
            }
        );
        assert_eq!(serde_json::to_value(target).unwrap(), legacy);
        let turned = SwapTarget::RotatedMinion {
            unit_id: 15,
            at: Loc {
                sq: 7,
                region: Region::Surface,
            },
            placement: Loc {
                sq: 8,
                region: Region::Surface,
            },
            rotation: FootprintRotation::Clockwise,
        };
        let encoded = serde_json::to_value(turned).unwrap();
        assert_eq!(encoded["variant"], "RotatedMinion");
        assert_eq!(encoded["fields"]["rotation"], "Clockwise");
        assert_eq!(
            serde_json::from_value::<SwapTarget>(encoded).unwrap(),
            turned
        );
    }
}
