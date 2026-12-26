//! Parameterised unit abilities and deathrites driven by generated declarations.

use crate::cards::{Keywords, Rarity};
use crate::damage::scripted::{self, Return};
use crate::ecs::geometry;
use crate::effects::{
    EffectCtx, ScriptRegistry, TraceHit, banish_minion, grant_ward, move_unit_to, summon_token,
    unit_ward_blocks,
};
use crate::grid::{Loc, Region, adjacent_area, adjacent_mask, bit, nearby_mask};
use crate::hooks::CardHooks;
use crate::stackvec::StackVec;
use crate::state::{GameState, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetRange {
    Adjacent,
    Nearby,
    Steps(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnitRuleDeathrite {
    SummonTokenHere { token: crate::cards::CardId },
    SummonTokenEachAdjacent { token: crate::cards::CardId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnitRuleAbilitySpec {
    pub(crate) once_per_turn: bool,
    pub(crate) effect: UnitRuleAbility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnitRuleAbility {
    TapLocationDamage {
        range: TargetRange,
        amount: i16,
        exclude_self: bool,
        token_per_death: Option<crate::cards::CardId>,
    },
    TapGainMana {
        amount: u8,
    },
    TapSurfaceAndStrikeNearby,
    WardAdjacentOtherMinion,
    DamageAndUntapAdjacentOrdinary {
        amount: i16,
    },
    BanishWeakMinionsAtAdjacent {
        max_power: i16,
    },
    MoveToAdjacentWaterSite,
}

fn can_tap_for_ability(state: &GameState, unit: &Unit) -> bool {
    !unit.tapped
        && !unit.is_disabled()
        && (unit.is_avatar
            || unit.entered_turn != state.turn
            || state.unit_keywords(unit).has(Keywords::CHARGE))
}

fn tap_source(state: &mut GameState, ctx: &EffectCtx) -> bool {
    let Some(uid) = ctx.source_unit else {
        return false;
    };
    let Some(ui) = state.unit_index(uid) else {
        return false;
    };
    if state.units[ui].tapped {
        return false;
    }
    state.units[ui].tapped = true;
    true
}

fn steps_mask(sq: u8, steps: u8, wrap: bool) -> u32 {
    let mut visited = bit(sq);
    let mut frontier = visited;
    for _ in 0..steps {
        let mut next = 0u32;
        let mut m = frontier;
        while m != 0 {
            let s = m.trailing_zeros() as u8;
            m &= m - 1;
            next |= adjacent_mask(s, wrap);
        }
        frontier = next & !visited;
        visited |= frontier;
    }
    visited
}

fn emit_mask_locations(mut mask: u32, add: &mut dyn FnMut(Option<u8>, Option<u16>)) {
    while mask != 0 {
        let sq = mask.trailing_zeros() as u8;
        mask &= mask - 1;
        add(Some(sq), None);
    }
}

fn range_mask(sq: u8, range: TargetRange, wrap: bool) -> u32 {
    match range {
        TargetRange::Adjacent => adjacent_area(sq, wrap),
        TargetRange::Nearby => nearby_mask(sq, wrap),
        TargetRange::Steps(n) => steps_mask(sq, n, wrap),
    }
}

/// Capture stable IDs before damage or removal can compact the unit table.
/// A unit that overlaps several matching locations still occurs once.
pub(crate) fn matching_units(
    state: &GameState,
    accept: impl Fn(&Unit) -> bool,
) -> StackVec<u16, { crate::state::UNIT_CAPACITY }> {
    let mut targets = StackVec::new();
    for unit in &state.units {
        if accept(unit) {
            targets.push(unit.id);
        }
    }
    targets
}

pub(crate) fn run_deathrite(state: &mut GameState, ctx: &EffectCtx) {
    let Some(rule) = ctx.source_card.unit_rule_deathrite() else {
        return;
    };
    apply_deathrite(state, ctx, rule);
}

pub(crate) fn apply_deathrite(state: &mut GameState, ctx: &EffectCtx, rule: UnitRuleDeathrite) {
    match rule {
        UnitRuleDeathrite::SummonTokenHere { token } => {
            summon_token(state, token, ctx.controller, ctx.sq, ctx.region);
        }
        UnitRuleDeathrite::SummonTokenEachAdjacent { token } => {
            let mut adj = adjacent_area(ctx.sq, state.edges_connected());
            while adj != 0 {
                let sq = adj.trailing_zeros() as u8;
                adj &= adj - 1;
                summon_token(state, token, ctx.controller, sq, ctx.region);
            }
        }
    }
}

pub(crate) fn choices_for(
    state: &GameState,
    unit: &Unit,
    effect: UnitRuleAbility,
    add: &mut dyn FnMut(Option<u8>, Option<u16>),
) {
    match effect {
        UnitRuleAbility::TapLocationDamage { range, .. } => {
            if can_tap_for_ability(state, unit) {
                emit_mask_locations(range_mask(unit.sq, range, state.edges_connected()), add);
            }
        }
        UnitRuleAbility::TapGainMana { .. } => {
            if can_tap_for_ability(state, unit) {
                add(None, None);
            }
        }
        UnitRuleAbility::TapSurfaceAndStrikeNearby => {
            if unit.region == Region::Underwater
                && can_tap_for_ability(state, unit)
                && crate::catalog::site_modifiers::blocked_water_transitions(state, unit)
                    & bit(unit.sq)
                    == 0
            {
                add(None, None);
            }
        }
        UnitRuleAbility::WardAdjacentOtherMinion => {
            let adj = adjacent_area(unit.sq, state.edges_connected());
            for target in &state.units {
                if !target.is_avatar
                    && target.id != unit.id
                    && state.can_gain_ward(target)
                    && geometry::overlaps_area(
                        state,
                        target,
                        Loc {
                            sq: unit.sq,
                            region: unit.region,
                        },
                        adj,
                    )
                {
                    add(None, Some(target.id));
                }
            }
        }
        UnitRuleAbility::DamageAndUntapAdjacentOrdinary { .. } => {
            let adj = adjacent_area(unit.sq, state.edges_connected());
            for target in &state.units {
                if !target.is_avatar
                    && target.card.def().rarity == Rarity::Ordinary
                    && state.can_target_unit(unit, target)
                    && geometry::overlaps_area(
                        state,
                        target,
                        Loc {
                            sq: unit.sq,
                            region: unit.region,
                        },
                        adj,
                    )
                {
                    add(None, Some(target.id));
                }
            }
        }
        UnitRuleAbility::BanishWeakMinionsAtAdjacent { .. } => {
            emit_mask_locations(adjacent_area(unit.sq, state.edges_connected()), add);
        }
        UnitRuleAbility::MoveToAdjacentWaterSite => {
            let adj_water =
                adjacent_mask(unit.sq, state.edges_connected()) & state.terrain_masks().water;
            emit_mask_locations(adj_water, add);
        }
    }
}

pub(crate) fn run_resolve<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: &EffectCtx,
    effect: UnitRuleAbility,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    match effect {
        UnitRuleAbility::TapLocationDamage {
            amount,
            exclude_self,
            token_per_death,
            ..
        } => {
            let Some(sq) = ctx.target_sq else { return };
            if !tap_source(state, ctx) {
                return;
            }
            let at = Loc {
                sq,
                region: ctx.region,
            };
            let targets = matching_units(state, |u| {
                (!exclude_self || ctx.source_unit != Some(u.id)) && geometry::occupies(state, u, at)
            });
            let after =
                token_per_death.map_or(Return::Settlement, |token| Return::SummonPerFatalHit {
                    player: ctx.controller,
                    token,
                    at,
                });
            return scripted::start_effect::<TRACE, R>(
                state,
                *ctx,
                targets.iter().map(|&id| (id, amount)),
                after,
                registry,
                trace,
            );
        }
        UnitRuleAbility::TapGainMana { amount } => {
            if !tap_source(state, ctx) {
                return;
            }
            state.gain_mana(ctx.controller, amount);
        }
        UnitRuleAbility::TapSurfaceAndStrikeNearby => {
            let Some(uid) = ctx.source_unit else { return };
            if !tap_source(state, ctx) {
                return;
            }
            move_unit_to(state, uid, ctx.sq, Region::Surface);
            let mask = nearby_mask(ctx.sq, state.edges_connected());
            let origin = Loc {
                sq: ctx.sq,
                region: Region::Surface,
            };
            let targets = matching_units(state, |u| {
                u.id != uid && geometry::overlaps_area(state, u, origin, mask)
            });
            return scripted::start_ability_strikes::<TRACE, R>(
                state, uid, &targets, registry, trace,
            );
        }
        UnitRuleAbility::WardAdjacentOtherMinion => {
            let Some(tid) = ctx.target_unit else { return };
            grant_ward(state, tid);
        }
        UnitRuleAbility::DamageAndUntapAdjacentOrdinary { amount } => {
            let Some(tid) = ctx.target_unit else { return };
            let Some(index) = state.unit_index(tid) else {
                return;
            };
            if !unit_ward_blocks(&mut state.units[index], ctx.controller) {
                return scripted::start_effect::<TRACE, R>(
                    state,
                    *ctx,
                    [(tid, amount)],
                    Return::UntapOnDamage {
                        target: tid,
                        minimum: amount,
                    },
                    registry,
                    trace,
                );
            }
        }
        UnitRuleAbility::BanishWeakMinionsAtAdjacent { max_power } => {
            let Some(sq) = ctx.target_sq else { return };
            let at = Loc {
                sq,
                region: ctx.region,
            };
            let targets = matching_units(state, |u| {
                !u.is_avatar
                    && geometry::occupies(state, u, at)
                    && state.unit_attack(u) <= max_power
            });
            for &id in &targets {
                banish_minion(state, id, true);
            }
        }
        UnitRuleAbility::MoveToAdjacentWaterSite => {
            let Some(uid) = ctx.source_unit else { return };
            let Some(sq) = ctx.target_sq else { return };
            move_unit_to(state, uid, sq, ctx.region);
        }
    }
    crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
}

pub fn register(_table: &mut [CardHooks]) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_by_name, named};
    use crate::effects::summon_token;
    use crate::engine::{DeckSpec, create_game_with_first};
    use crate::state::{Phase, Site};

    // Semantic projection for an Ordinary untap need only cover a skip flag and
    // tapping. Revisit it if a future Ordinary unit can substitute a destruction.
    #[test]
    fn ordinary_untap_does_not_have_a_kill_replacement() {
        use crate::generated_rule_permissions::Interaction;
        for def in crate::generated_cards::CARDS {
            if def.rarity == Rarity::Ordinary {
                assert!(
                    !matches!(
                        crate::cards::CardId(def.id).interaction(),
                        Some(Interaction::ConstrictUntilUntapKill { .. })
                    ),
                    "revisit Ordinary untap effects for {}",
                    def.name
                );
            }
        }
    }

    fn resolve_for(state: &mut GameState, ctx: &EffectCtx, effect: UnitRuleAbility) {
        run_resolve::<false, _>(
            state,
            ctx,
            effect,
            &crate::StaticScriptRegistry::build(),
            &mut Vec::new(),
        );
    }

    fn test_state() -> GameState {
        let deck = |avatar: &str| DeckSpec {
            collection: Vec::new(),
            avatar: card_by_name(avatar).unwrap(),
            spellbook: Vec::new(),
            atlas: Vec::new(),
        };
        let mut state =
            create_game_with_first([deck("Avatar of Earth"), deck("Avatar of Air")], 11, 0);
        state.phase = Phase::Main;
        state.active_player = 0;
        let valley = card_by_name("Valley").unwrap();
        state.sites[7] = Some(Site::played(valley, 0, 7));
        state.sites[8] = Some(Site::played(valley, 0, 8));
        state
    }

    #[test]
    fn tap_gain_mana_honours_amount() {
        let mut state = test_state();
        let uid = summon_token(&mut state, named::Skeleton, 0, 7, Region::Surface).unwrap();
        let ctx = EffectCtx {
            source_card: named::Skeleton,
            source_unit: Some(uid),
            controller: 0,
            sq: 7,
            region: Region::Surface,
            target_unit: None,
            target_sq: None,
        };
        let before = state.available_mana(0);
        resolve_for(&mut state, &ctx, UnitRuleAbility::TapGainMana { amount: 4 });
        assert_eq!(state.available_mana(0), before + 4);
        assert!(state.units[state.unit_index(uid).unwrap()].tapped);
    }

    #[test]
    fn tap_location_damage_honours_amount_and_exclude_self() {
        let mut state = test_state();
        let src = summon_token(&mut state, named::Skeleton, 0, 7, Region::Surface).unwrap();
        let other = summon_token(&mut state, named::Skeleton, 1, 7, Region::Surface).unwrap();
        let survivor = summon_token(&mut state, named::Skeleton, 1, 7, Region::Surface).unwrap();
        let index = state.unit_index(survivor).unwrap();
        state.units[index].power_mod = 5;
        let ctx = EffectCtx {
            source_card: named::Skeleton,
            source_unit: Some(src),
            controller: 0,
            sq: 7,
            region: Region::Surface,
            target_unit: None,
            target_sq: Some(7),
        };
        resolve_for(
            &mut state,
            &ctx,
            UnitRuleAbility::TapLocationDamage {
                range: TargetRange::Nearby,
                amount: 3,
                exclude_self: true,
                token_per_death: None,
            },
        );
        assert_eq!(state.units[state.unit_index(src).unwrap()].damage, 0);
        assert!(state.unit_index(other).is_none());
        assert_eq!(state.units[state.unit_index(survivor).unwrap()].damage, 3);
    }

    #[test]
    fn banish_weak_minions_honours_max_power() {
        let mut state = test_state();
        let weak = summon_token(&mut state, named::Skeleton, 1, 8, Region::Surface).unwrap();
        let ctx = EffectCtx {
            source_card: named::Skeleton,
            source_unit: None,
            controller: 0,
            sq: 7,
            region: Region::Surface,
            target_unit: None,
            target_sq: Some(8),
        };
        resolve_for(
            &mut state,
            &ctx,
            UnitRuleAbility::BanishWeakMinionsAtAdjacent { max_power: 0 },
        );
        assert!(state.unit_index(weak).is_some());
        resolve_for(
            &mut state,
            &ctx,
            UnitRuleAbility::BanishWeakMinionsAtAdjacent { max_power: 2 },
        );
        assert!(state.unit_index(weak).is_none());
    }
}
