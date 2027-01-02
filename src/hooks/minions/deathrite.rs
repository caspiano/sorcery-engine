//! Parameterised Deathrite hooks driven by generated declarations.

use crate::catalog::minion_conditions::{set_avatar_max_life, set_proceed_to_end_phase};
use crate::catalog::minion_entry::{Step, offer};
use crate::damage::scripted::{self, Return};
use crate::ecs::geometry;
use crate::effects::{
    EffectCtx, ScriptRegistry, TraceHit, bounce_minion, bounce_unit, grant_ward, kill_unit_id,
    summon_token, unit_ward_blocks,
};
use crate::engine::{Action, WardBearer};
use crate::grid::{Loc, adjacent_area, nearby_mask};
use crate::hooks::units_artifacts::matching_units;
use crate::sites::placement::{Anchor, SitePlay, Spot};
use crate::state::GameState;
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HookDeathrite {
    ReturnSelfIfOtherMortal,
    DamageUnitsHere {
        amount: i16,
    },
    ReturnSelfToHand,
    ProceedToEndPhase,
    SetPlayersMaxLifeToCurrent,
    SummonTokenHereForOpponent {
        token: crate::cards::CardId,
        count: u8,
    },
    WardAlliedMinion,
    WardHereSite,
    StrikeEachNearbyEnemy,
    KillAdjacentEnemyMinion,
    PlayTopSiteToAdjacentVoidOrRubble,
}

/// Each pending choice retains the triggering context, even during death ordering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum Decision {
    WardAlly,
    MayWardSite,
    KillAdjacentEnemy,
    PlaceTopSite,
    CopySite { sq: u8 },
}

impl Decision {
    /// "Play your top site to an adjacent void or Rubble."
    fn top_site(state: &GameState, ctx: &EffectCtx) -> SitePlay {
        SitePlay::adjacent_to(state, ctx.controller, Anchor::Square(ctx.sq))
    }

    /// The player chose the square before they saw the site, so it goes there or nowhere.
    fn top_spots(state: &GameState, ctx: &EffectCtx, sq: u8) -> impl Iterator<Item = Spot> + use<> {
        Self::top_site(state, ctx).atlas_plays(state).into_iter().filter(move |spot| spot.sq == sq && spot.direction.is_none())
    }

    pub(crate) fn choices(
        self,
        state: &GameState,
        ctx: &EffectCtx,
        out: &mut SmallVec<[Action; 4]>,
    ) {
        match self {
            Self::WardAlly => {
                for unit in &state.units {
                    if unit.controller == ctx.controller
                        && !unit.is_avatar
                        && unit.is_alive()
                        && state.can_gain_ward(unit)
                    {
                        out.push(Action::ChooseWard {
                            bearer: Some(WardBearer::Unit(unit.id)),
                        });
                    }
                }
            }
            Self::MayWardSite => {
                if let Some(site) = &state.sites[usize::from(ctx.sq)]
                    && !site.ward
                    && !crate::courts::site_is_disabled(state, site)
                {
                    out.push(Action::ChooseWard {
                        bearer: Some(WardBearer::Site(ctx.sq)),
                    });
                    out.push(Action::ChooseWard { bearer: None });
                }
            }
            Self::KillAdjacentEnemy => {
                let area = adjacent_area(ctx.sq, state.edges_connected());
                let origin = Loc {
                    sq: ctx.sq,
                    region: ctx.region,
                };
                let source = ctx.source_unit.and_then(|id| state.unit_index(id));
                for u in &state.units {
                    if !u.is_avatar
                        && u.controller != ctx.controller
                        && u.is_alive()
                        && geometry::overlaps_area(state, u, origin, area)
                        && !u.protected_from_card(state, ctx.source_card)
                        && source.map_or_else(
                            || {
                                !u.stealth
                                    && !crate::catalog::site_modifiers::varmint_warrens_protects(
                                        state,
                                        u,
                                        ctx.controller,
                                    )
                            },
                            |i| state.can_see_unit(&state.units[i], u),
                        )
                    {
                        out.push(Action::ChooseEntity {
                            entity_id: Some(u.id),
                        });
                    }
                }
            }
            Self::PlaceTopSite => {
                // The offered squares must not disclose the contents of a blind atlas.
                if state.has_no_atlas(ctx.controller)
                    || state.players[usize::from(ctx.controller)].atlas.is_empty()
                {
                    return;
                }
                let open = Self::top_site(state, ctx).open();
                out.extend(geometry::squares(open).map(|sq| Action::ChooseSquare { sq: Some(sq) }));
            }
            Self::CopySite { sq } => {
                out.extend(Self::top_spots(state, ctx, sq).filter_map(|spot| spot.copy_from)
                    .map(|source| Action::ChooseSquare { sq: Some(source) }));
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
        match (self, action) {
            (
                Self::WardAlly,
                Action::ChooseWard {
                    bearer: Some(WardBearer::Unit(id)),
                },
            ) => grant_ward(state, id),
            (
                Self::MayWardSite,
                Action::ChooseWard {
                    bearer: Some(WardBearer::Site(sq)),
                },
            ) => {
                state.sites[usize::from(sq)]
                    .as_mut()
                    .expect("validated site")
                    .ward = true;
            }
            (
                Self::KillAdjacentEnemy,
                Action::ChooseEntity {
                    entity_id: Some(id),
                },
            ) => {
                if let Some(slot) = state.unit_index(id)
                    && !unit_ward_blocks(&mut state.units[slot], ctx.controller)
                {
                    kill_unit_id(state, id);
                }
            }
            (Self::PlaceTopSite, Action::ChooseSquare { sq: Some(sq) }) => {
                let spot = Self::top_spots(state, &ctx, sq).next();
                if spot.is_some_and(|spot| spot.copy_from.is_some()) {
                    offer::<TRACE, R>(
                        state,
                        ctx,
                        Step::Deathrite(Self::CopySite { sq }),
                        registry,
                        trace,
                    );
                } else if let Some(spot) = spot {
                    spot.play::<TRACE, R>(state, ctx.controller, None, registry, trace);
                }
            }
            (
                Self::CopySite { sq },
                Action::ChooseSquare {
                    sq: Some(source_sq),
                },
            ) => {
                let spot = Spot { sq, copy_from: Some(source_sq), direction: None };
                spot.play::<TRACE, R>(state, ctx.controller, None, registry, trace);
            }
            _ => {}
        }
    }
}

/// The generated Genesis table calls this only for a shared printed trigger.
pub(crate) fn genesis<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: &EffectCtx,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> bool {
    let Some(rule) = ctx.source_card.hook_deathrite() else {
        return false;
    };
    crate::summon::unit_genesis::begin::<TRACE>(state, ctx, trace);
    run_with::<TRACE, R>(state, ctx, rule, registry, trace);
    true
}

pub(crate) fn run(state: &mut GameState, ctx: &EffectCtx) {
    let Some(rule) = ctx.source_card.hook_deathrite() else {
        return;
    };
    run_with::<false, _>(state, ctx, rule, &*crate::RULES, &mut Vec::new());
}

pub(crate) fn run_with<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: &EffectCtx,
    rule: HookDeathrite,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let choose = |s: &mut GameState, decision, trace: &mut Vec<TraceHit>| {
        offer::<TRACE, R>(s, *ctx, Step::Deathrite(decision), registry, trace);
    };
    match rule {
        HookDeathrite::ReturnSelfIfOtherMortal => {
            let Some(uid) = ctx.source_unit else { return };
            let has_other_mortal = state.units.iter().any(|u| {
                u.id != uid
                    && u.controller == ctx.controller
                    && u.is_alive()
                    && state.belongs_to(u, crate::generated_cards::MORTAL_MINION_TYPE)
            });
            if has_other_mortal {
                bounce_minion(state, uid);
            }
        }
        HookDeathrite::DamageUnitsHere { amount } => {
            let at = Loc {
                sq: ctx.sq,
                region: ctx.region,
            };
            let targets = matching_units(state, |u| {
                Some(u.id) != ctx.source_unit && geometry::occupies(state, u, at)
            });
            scripted::start_effect::<TRACE, R>(
                state,
                *ctx,
                targets.iter().map(|&id| (id, amount)),
                Return::Caller,
                registry,
                trace,
            );
        }
        HookDeathrite::ReturnSelfToHand => {
            if let Some(uid) = ctx.source_unit {
                bounce_unit(state, uid);
            }
        }
        HookDeathrite::SetPlayersMaxLifeToCurrent => {
            for p in [0u8, 1] {
                if let Some(av) = state.avatar_of(p) {
                    set_avatar_max_life(state, p, av.life);
                }
            }
        }
        HookDeathrite::ProceedToEndPhase => {
            set_proceed_to_end_phase(state);
        }
        HookDeathrite::SummonTokenHereForOpponent { token, count } => {
            for _ in 0..count {
                summon_token(state, token, 1 - ctx.controller, ctx.sq, ctx.region);
            }
        }
        HookDeathrite::WardAlliedMinion => choose(state, Decision::WardAlly, trace),
        HookDeathrite::WardHereSite => choose(state, Decision::MayWardSite, trace),
        HookDeathrite::KillAdjacentEnemyMinion => choose(state, Decision::KillAdjacentEnemy, trace),
        HookDeathrite::PlayTopSiteToAdjacentVoidOrRubble => {
            choose(state, Decision::PlaceTopSite, trace)
        }
        HookDeathrite::StrikeEachNearbyEnemy => {
            let Some(uid) = ctx.source_unit else { return };
            let nearby = nearby_mask(ctx.sq, state.edges_connected());
            let origin = Loc {
                sq: ctx.sq,
                region: ctx.region,
            };
            let enemies = matching_units(state, |u| {
                u.controller != ctx.controller && geometry::overlaps_area(state, u, origin, nearby)
            });
            let strikes = crate::engine::strike_units_together(state, uid, &enemies);
            scripted::start_group::<TRACE, R>(state, strikes, None, registry, trace);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::named;
    use crate::effects::summon_token;

    use crate::grid::Region;

    fn apply_rule(state: &mut GameState, ctx: &EffectCtx, rule: HookDeathrite) {
        run_with::<false, _>(state, ctx, rule, &*crate::RULES, &mut Vec::new());
    }

    fn test_state() -> GameState {
        crate::hooks::test_realm(&[7])
    }

    #[test]
    fn damage_units_here_honours_amount() {
        let mut state = test_state();
        let src = summon_token(&mut state, named::Skeleton, 0, 7, Region::Surface).unwrap();
        let other = summon_token(&mut state, named::Skeleton, 1, 7, Region::Surface).unwrap();
        let ctx = EffectCtx::from_unit(&state.live_unit(src).unwrap());
        apply_rule(
            &mut state,
            &ctx,
            HookDeathrite::DamageUnitsHere { amount: 4 },
        );
        assert_eq!(state.units[state.unit_index(src).unwrap()].damage, 0);
        assert_eq!(state.units[state.unit_index(other).unwrap()].damage, 4);
    }

    #[test]
    fn summon_token_for_opponent_honours_count() {
        let mut state = test_state();
        let ctx = EffectCtx {
            source_card: named::Skeleton,
            source_unit: None,
            controller: 0,
            sq: 7,
            region: Region::Surface,
            target_unit: None,
            target_sq: None,
        };
        apply_rule(
            &mut state,
            &ctx,
            HookDeathrite::SummonTokenHereForOpponent {
                token: named::Skeleton,
                count: 2,
            },
        );
        let opp_skels = state
            .units
            .iter()
            .filter(|u| u.controller == 1 && u.sq == 7 && u.card == named::Skeleton)
            .count();
        assert_eq!(opp_skels, 2);
    }
}
