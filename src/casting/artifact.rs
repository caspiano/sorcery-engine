use crate::cards::{CardId, Keywords};
use crate::ecs::lifecycle::{NewEntity, SpawnPlan, Spawned};
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit};
use crate::engine::{CastTarget, check_state_based_with, fire_genesis};
use crate::grid::{CardinalDirection, Loc, NUM_SQUARES, Region, bit};
use crate::state::{GameState, PlayerId, Unit};

#[derive(Clone, Copy)]
pub(super) struct Conjurer {
    pub id: u16,
    pub origin: Option<Loc>,
}

impl Conjurer {
    fn can_reach(self, state: &GameState, player: PlayerId, card: CardId, unit: &Unit, at: Loc) -> bool {
        if unit.controller == player || !crate::catalog::equipment_rules::targets_enemy_bearer(card) {
            return true;
        }
        let from = if let Some(slot) = state.unit_index(self.id) {
            let caster = &state.units[slot];
            if !state.can_see_unit(caster, unit) {
                return false;
            }
            super::permanent::cast_location(state, caster, self.origin)
        } else {
            if unit.stealth || crate::catalog::site_modifiers::varmint_warrens_protects(state, unit, player) {
                return false;
            }
            state.artifacts.iter().find(|a| a.id == self.id)
                .map(|a| Loc { sq: a.sq, region: a.region })
        };
        from.is_some_and(|origin| crate::ecs::geometry::locations_share_region(state, origin, at))
    }
}

pub(crate) struct Placement {
    pub sq: u8,
    pub region: Region,
    pub carried_by: Option<u16>,
    pub facing: u8,
}

pub(crate) fn uses_facing(card: CardId) -> bool {
    card.sentinel_trap_damage().is_some()
}

pub(crate) fn facing_index(direction: CardinalDirection) -> u8 {
    match direction {
        CardinalDirection::North => 0,
        CardinalDirection::East => 1,
        CardinalDirection::South => 2,
        CardinalDirection::West => 3,
    }
}

fn can_equip(state: &GameState, card: CardId, player: PlayerId, unit: &Unit) -> bool {
    !card.def().is_monument
        && !crate::catalog::permanent_actions::is_treasure_card(card)
        && !card.def().keywords.has(Keywords::AUTOMATON)
        && (unit.controller == player
            || (matches!(card.equipment_permission(),Some(crate::generated_rule_permissions::EquipmentPermission::CastOnAnyUnit {include_avatar}) if include_avatar || !unit.is_avatar))
            || crate::catalog::equipment_rules::equipment_allows_bearer(state, player, card, unit))
}

/// Squares a card may be conjured on. Treasures stand for a site the opponent picks later.
fn cast_sites(state: &GameState, player: PlayerId, card: CardId) -> u32 {
    if crate::catalog::permanent_actions::is_treasure_card(card) {
        return crate::catalog::permanent_actions::treasure_sites(state, player, card);
    }
    state.site_owner_mask(player) | crate::catalog::permanent_actions::forge_sites(state, card)
}

pub(super) fn placement(
    state: &GameState,
    player: PlayerId,
    card: CardId,
    caster: Conjurer,
    target: CastTarget,
) -> Option<Placement> {
    let on_site = |sq, facing| {
        (usize::from(sq) < NUM_SQUARES
            && cast_sites(state, player, card) & bit(sq) != 0
            && (!matches!(card.equipment_rule(),Some(crate::generated_rule_permissions::EquipmentRule::BackRowCourt{..}))
                || crate::catalog::equipment_rules::in_back_row(sq, player)))
        .then_some(Placement {
                sq,
                region: if crate::catalog::permanent_actions::is_treasure_card(card) {
                    crate::catalog::permanent_actions::treasure_region(card)
                } else {
                    Region::Surface
                },
                carried_by: None,
                facing,
            },
        )
    };
    match target {
        // Archived Sentinel Trap casts used North as their implicit facing.
        CastTarget::Artifact(Loc {
            sq,
            region: Region::Surface,
        }) => on_site(sq, 0),
        CastTarget::FacingArtifact { sq, direction, .. } if uses_facing(card) => {
            on_site(sq, facing_index(direction))
        }
        CastTarget::CarriedArtifact { unit_id } | CastTarget::Equip { unit_id, .. } => {
            let unit = state
                .units
                .iter()
                .find(|unit| unit.id == unit_id && can_equip(state, card, player, unit))?;
            let at = if let CastTarget::Equip { at, .. } = target {
                crate::ecs::geometry::locations(state, unit).find(|&location| location == at)?
            } else {
                Loc {
                    sq: unit.sq,
                    region: crate::ecs::geometry::cargo_region(state, unit, unit.sq),
                }
            };
            caster.can_reach(state, player, card, unit, at).then_some(Placement {
                sq: at.sq,
                region: at.region,
                carried_by: Some(unit_id),
                facing: 0,
            })
        }
        _ => None,
    }
}

pub(super) fn offer(
    state: &GameState,
    player: PlayerId,
    card: CardId,
    caster: Conjurer,
    mut push: impl FnMut(CastTarget),
) {
    let sites = cast_sites(state, player, card);
    for sq in (0..NUM_SQUARES as u8).filter(|&sq| {
        sites & bit(sq) != 0
            && (!crate::catalog::permanent_actions::is_treasure_card(card)
                || crate::catalog::permanent_actions::treasure_cast_site(state, player, card) == Some(sq))
            && (!matches!(card.equipment_rule(),Some(crate::generated_rule_permissions::EquipmentRule::BackRowCourt{..}))
                || crate::catalog::equipment_rules::in_back_row(sq, player))
    }) {
        if uses_facing(card) {
            for direction in CardinalDirection::ALL {
                push(CastTarget::FacingArtifact { sq, direction });
            }
        } else {
            push(CastTarget::Artifact(Loc {
                sq,
                region: Region::Surface,
            }));
        }
    }
    if !uses_facing(card) {
        for unit in state
            .units
            .iter()
            .filter(|unit| can_equip(state, card, player, unit))
        {
            let unit_id = unit.id;
            if unit.footprint.is_some() {
                for at in crate::ecs::geometry::locations(state, unit) {
                    if caster.can_reach(state, player, card, unit, at) {
                        push(CastTarget::Equip { unit_id, at });
                    }
                }
            } else if caster.can_reach(state, player, card, unit, Loc {
                sq: unit.sq,
                region: crate::ecs::geometry::cargo_region(state, unit, unit.sq),
            }) {
                push(CastTarget::CarriedArtifact { unit_id });
            }
        }
    }
}


pub(crate) fn enter<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    entry: SpawnPlan,
    location: Loc,
    copied: bool,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let NewEntity::Artifact(artifact) = entry.entry() else {
        unreachable!("prepared artifact entry")
    };
    let entry = if copied { entry.as_copied_token() } else { entry };
    let Spawned::Artifact(id) = entry.commit(state) else {
        unreachable!("prepared artifact entry")
    };
    if let Some(bearer_id) = artifact.carried_by {
        crate::catalog::equipment_rules::on_equipped_cast(state, artifact.card, bearer_id, id.into());
    }
    let ctx = EffectCtx {
        source_card: artifact.card,
        source_unit: None,
        controller: artifact.controller,
        sq: location.sq,
        region: location.region,
        target_unit: None,
        target_sq: None,
    };
    crate::catalog::permanent_actions::treasure_entered(state, id.into());
    state.refresh_ongoing_effects();
    if !crate::catalog::cage::genesis::<TRACE, R>(state, id.into(), registry, trace) {
        fire_genesis::<TRACE, R>(state, &ctx, registry, trace);
        check_state_based_with::<TRACE, R>(state, registry, trace);
    }
}
