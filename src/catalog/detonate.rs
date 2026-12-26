//! Detonate binds an occupied location before destruction splits the spell.
use crate::catalog::book_of_blessings::Deferred;
use crate::ecs::access::{AccessPayload, AccessPrompt};
use crate::ecs::geometry::{locations, overlaps_area};
use crate::ecs::lifecycle::{ArtifactDestination, ArtifactOrder, remove_artifact_at};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, check_state_based_with};
use crate::grid::{Loc, bit};
use crate::state::{Artifact, GameState, Phase, PlayerId, Unit};
use crate::unit_magic::FinalZone;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Detonate {
    ctx: EffectCtx,
    zone: FinalZone,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Deferred::is_empty"))]
    blessings: Deferred,
}

impl Detonate {
    fn can_destroy_unit(self, unit: &Unit) -> bool {
        !unit.is_avatar
            && !unit.marked_for_death
            && (unit.owner == self.ctx.controller || unit.controller == self.ctx.controller)
    }

    fn can_destroy_artifact(self, state: &GameState, artifact: &Artifact) -> bool {
        artifact.owner == self.ctx.controller
            || state.artifact_controller(artifact) == Some(self.ctx.controller)
    }
}

impl AccessPayload for Detonate {
    fn source(self, _: &GameState) -> Option<crate::cards::CardId> {
        Some(self.ctx.source_card)
    }

    fn player(self) -> PlayerId {
        self.ctx.controller
    }

    fn actions(self, state: &GameState, _player: PlayerId, mut offer: impl FnMut(Action)) {
        for unit in state
            .units
            .iter()
            .filter(|unit| self.can_destroy_unit(unit))
        {
            for at in locations(state, unit) {
                offer(Action::ChooseEntityAt {
                    entity_id: unit.id,
                    at,
                });
            }
        }
        for artifact in state
            .artifacts
            .iter()
            .filter(|artifact| self.can_destroy_artifact(state, artifact))
        {
            offer(Action::ChooseEntityAt {
                entity_id: artifact.id,
                at: Loc {
                    sq: artifact.sq,
                    region: artifact.region,
                },
            });
        }
    }
}

pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: EffectCtx,
    zone: FinalZone,
    blessings: Deferred,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if TRACE {
        trace.push(TraceHit {
            card: ctx.source_card,
            controller: ctx.controller,
            hook_kind: HookKind::Cast,
        });
    }
    #[cfg(feature = "ecs-replay")]
    crate::ecs::snapshot::cast_route(ctx.source_card, "Native", "detonate::respond");
    let pending = Detonate { ctx, zone, blessings };
    if state
        .units
        .iter()
        .any(|unit| pending.can_destroy_unit(unit))
        || state
            .artifacts
            .iter()
            .any(|artifact| pending.can_destroy_artifact(state, artifact))
    {
        state.spell_prompts.detonate = Some(AccessPrompt::new(state, pending));
    } else {
        check_state_based_with::<TRACE, R>(state, registry, trace);
        zone.after_deaths(state);
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    action: Action,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let invalid = "illegal Detonate choice";
    let Action::ChooseEntityAt { entity_id, at } = action else {
        return Err(invalid);
    };
    let pending = state.spell_prompts.detonate.as_ref().expect("pending Detonate").payload();
    if player != pending.ctx.controller {
        return Err(invalid);
    }
    let unit = state.unit_index(entity_id).filter(|&index| {
        let unit = &state.units[index];
        pending.can_destroy_unit(unit) && locations(state, unit).any(|location| location == at)
    });
    let artifact = state.artifacts.iter().position(|artifact| {
        artifact.id == entity_id
            && artifact.sq == at.sq
            && artifact.region == at.region
            && pending.can_destroy_artifact(state, artifact)
    });
    if let Some(index) = artifact {
        let artifact = state.artifacts[index];
        if !state.artifact_is_token(&artifact) {
            state.reserve_cemetery(artifact.owner, 1)
                .map_err(|_| "cannot reserve Detonate destruction")?;
        }
    } else if unit.is_none() {
        return Err(invalid);
    }

    AccessPrompt::complete(&mut state.spell_prompts.detonate, player, action, invalid)?;
    if let Some(index) = unit {
        pending.blessings.ward_chosen::<TRACE>(state, player, entity_id, trace);
        state.units[index].request_destruction();
    } else if let Some(index) = artifact {
        remove_artifact_at(
            state,
            index,
            ArtifactDestination::Cemetery,
            ArtifactOrder::KeepOrder,
        )
        .expect("reserved Detonate destruction");
    }
    let explosion = Explosion {
        ctx: pending.ctx,
        at,
        zone: pending.zone,
    };
    check_state_based_with::<TRACE, R>(state, registry, trace);
    if state.phase != Phase::Over && state.death_flow.is_some() {
        crate::resolution::death::suspend_step(state, crate::resolution::death::Continuation::Detonate(explosion));
    } else {
        explosion.resolve::<TRACE, R>(state, registry, trace);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Explosion {
    ctx: EffectCtx,
    at: Loc,
    zone: FinalZone,
}

impl Explosion {
    pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        if state.phase == Phase::Over {
            self.cancel(state);
            return;
        }
        let Some(crate::generated_rule_permissions::SpellPlan::DestroyOwnedOrControlledThenExplode{damage})=self.ctx.source_card.spell_plan() else {self.cancel(state);return};
        let hits: smallvec::SmallVec<[(u16, i16); 4]> = state
            .units
            .iter()
            .filter(|unit| overlaps_area(state, unit, self.at, bit(self.at.sq)))
            .map(|unit| (unit.id, damage))
            .collect();
        crate::damage::scripted::start_effect::<TRACE, R>(
            state,
            self.ctx,
            hits,
            crate::damage::scripted::Return::Spell(self.zone),
            registry,
            trace,
        );
    }

    pub(crate) fn cancel(self, state: &mut GameState) {
        self.zone.transfer(state);
    }
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(spell) = state.spell_prompts.detonate.take() {
        spell.payload().zone.transfer(state);
    }
}
