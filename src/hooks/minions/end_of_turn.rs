//! Generated turn triggers use the same decision frame as minion entry and Deathrites.

use crate::catalog::minion_entry::{Step, offer};
use crate::ecs::geometry;
use crate::effects::{EffectCtx, NoopRegistry, ScriptRegistry, TraceHit, kill_minion, untap_unit};
use crate::engine::{Action, OptionalEffect};
use crate::grid::{Loc, Region};
use crate::movement::{self, MovePath};
use crate::state::{GameState, Unit};
use smallvec::SmallVec;

use crate::generated_rule_permissions::{EndTurnScope, HookEndOfTurn};

impl EndTurnScope {
    fn contains(self, state: &GameState, source: &Unit, other: &Unit) -> bool {
        match self {
            Self::Here => geometry::units_share_location(state, source, other),
            Self::Nearby => geometry::in_proximity(state, source, other, true),
        }
    }
}

/// Synchronous registry adapter. Engine dispatch supplies the actual registry via native_end_of_turn.
pub(crate) fn run(state: &mut GameState, ctx: &EffectCtx) {
    if let Some(rule) = ctx.source_card.hook_end_of_turn() {
        rule.start::<false, _>(state, ctx, &NoopRegistry, &mut Vec::new());
    }
}

fn source<'a>(state: &'a GameState, ctx: &EffectCtx) -> Option<&'a Unit> {
    let unit = &state.units[state.unit_index(ctx.source_unit?)?];
    (!unit.marked_for_death).then_some(unit)
}

impl HookEndOfTurn {
    pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        ctx: &EffectCtx,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        if self == HookEndOfTurn::KillSelf {
            if let Some(id) = ctx.source_unit {
                kill_minion(state, id);
            }
            return;
        }
        offer::<TRACE, R>(state, *ctx, Step::EndOfTurn(self), registry, trace);
    }

    pub(crate) fn choices(
        self,
        state: &GameState,
        ctx: &EffectCtx,
        out: &mut SmallVec<[Action; 4]>,
    ) {
        let Some(source) = source(state, ctx) else {
            return;
        };
        match self {
            HookEndOfTurn::KillSelf => {}
            HookEndOfTurn::UntapOtherAlly { scope } => {
                for other in &state.units {
                    if other.id != source.id
                        && other.controller == ctx.controller
                        && !other.marked_for_death
                        && other.tapped
                        && scope.contains(state, source, other)
                    {
                        out.push(Action::ChooseUnit { unit_id: other.id });
                    }
                }
            }
            HookEndOfTurn::MaySubmerge { scope } => {
                if scope.surface_water(state, source) != 0 {
                    let effect = OptionalEffect::Trigger {
                        source_id: source.id,
                    };
                    out.extend(
                        [false, true].map(|accept| Action::ChooseOptional { effect, accept }),
                    );
                }
            }
            HookEndOfTurn::StrikeSelfOrAdjacent => {
                // Only the other unit is a target. Striking oneself is always an alternative.
                out.push(Action::ChooseEntity {
                    entity_id: Some(source.id),
                });
                for other in &state.units {
                    if source.id != other.id
                        && !other.marked_for_death
                        && state.can_target_unit(source, other)
                        && geometry::in_proximity(state, source, other, false)
                    {
                        out.push(Action::ChooseEntity {
                            entity_id: Some(other.id),
                        });
                    }
                }
            }
            HookEndOfTurn::MayStep => {
                if state
                    .unit_keywords(source)
                    .has(crate::cards::Keywords::IMMOBILE)
                {
                    return;
                }
                let here = Loc {
                    sq: source.sq,
                    region: source.region,
                };
                for dest in movement::steps_from(state, source, state.terrain_masks()) {
                    if dest != here {
                        out.push(Action::ChooseStep { dest: Some(dest) });
                    }
                }
                if !out.is_empty() {
                    out.push(Action::ChooseStep { dest: None });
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
        let Some(source) = source(state, &ctx).copied() else {
            return;
        };
        match (self, action) {
            (HookEndOfTurn::UntapOtherAlly { .. }, Action::ChooseUnit { unit_id }) => {
                untap_unit(state, unit_id)
            }
            (HookEndOfTurn::MaySubmerge { scope }, Action::ChooseOptional { accept: true, .. }) => {
                let mask = scope.surface_water(state, &source);
                crate::movement::subsurface::occupants::<TRACE>(
                    state,
                    ctx.controller,
                    mask,
                    Region::Underwater,
                    0,
                    trace,
                );
            }
            (
                HookEndOfTurn::StrikeSelfOrAdjacent,
                Action::ChooseEntity {
                    entity_id: Some(target),
                },
            ) => {
                if target != source.id
                    && let Some(index) = state.unit_index(target)
                    && crate::effects::unit_ward_blocks(&mut state.units[index], ctx.controller)
                {
                    return;
                }
                crate::damage::scripted::start_strike::<TRACE, R>(
                    state,
                    source.id,
                    target,
                    crate::damage::scripted::Return::Caller,
                    registry,
                    trace,
                );
            }
            (HookEndOfTurn::MayStep, Action::ChooseStep { dest: Some(dest) }) => {
                if let Some(path) = MovePath::from_steps(&[dest]) {
                    movement::walk::<TRACE, R>(state, source.id, path, registry, trace);
                }
            }
            _ => {}
        }
    }
}

impl EndTurnScope {
    fn surface_water(self, state: &GameState, source: &Unit) -> u32 {
        if source.region != Region::Surface {
            return 0;
        }
        let here = geometry::occupied_squares(source);
        let area = match self {
            Self::Here => here,
            Self::Nearby => geometry::squares(here).fold(0, |mask, sq| {
                mask | crate::grid::nearby_mask(sq, state.edges_connected())
            }),
        };
        area & state.terrain_masks().water
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_by_name, named};
    use crate::effects::summon_token;
    use crate::engine::{DeckSpec, create_game_with_first};
    use crate::state::{Phase, Site};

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
    fn untap_other_ally_honours_scope() {
        let mut state = test_state();
        let src = summon_token(&mut state, named::Skeleton, 0, 7, Region::Surface).unwrap();
        let adj = summon_token(&mut state, named::Skeleton, 0, 8, Region::Surface).unwrap();
        let adj_idx = state.unit_index(adj).unwrap();
        state.units[adj_idx].tapped = true;
        let ctx = EffectCtx {
            source_card: named::Skeleton,
            source_unit: Some(src),
            controller: 0,
            sq: 7,
            region: Region::Surface,
            target_unit: None,
            target_sq: None,
        };
        HookEndOfTurn::UntapOtherAlly {
            scope: EndTurnScope::Here,
        }
        .start::<false, _>(&mut state, &ctx, &NoopRegistry, &mut Vec::new());
        assert!(state.units[state.unit_index(adj).unwrap()].tapped);
        HookEndOfTurn::UntapOtherAlly {
            scope: EndTurnScope::Nearby,
        }
        .start::<false, _>(&mut state, &ctx, &NoopRegistry, &mut Vec::new());
        assert!(!state.units[state.unit_index(adj).unwrap()].tapped);
    }

    #[test]
    fn kill_self_destroys_source_unit() {
        let mut state = test_state();
        let src = summon_token(&mut state, named::Skeleton, 0, 7, Region::Surface).unwrap();
        let ctx = EffectCtx {
            source_card: named::Skeleton,
            source_unit: Some(src),
            controller: 0,
            sq: 7,
            region: Region::Surface,
            target_unit: None,
            target_sq: None,
        };
        HookEndOfTurn::KillSelf.start::<false, _>(&mut state, &ctx, &NoopRegistry, &mut Vec::new());
        assert!(
            state.units[state.unit_index(src).unwrap()]
                .death_request
                .is_some()
        );
    }
}
