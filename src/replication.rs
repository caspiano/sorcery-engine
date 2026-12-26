use crate::engine::Placement;
use crate::ecs::access::{AccessPayload, AccessPrompt};
use crate::ecs::lifecycle::{NewEntity, SpawnPlan};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, check_state_based_with};
use crate::grid::{CardinalDirection, Loc, Region};
use crate::casting::minion::REGIONS;
use crate::state::{Artifact, GameState, PlayerId};
use crate::unit_magic::FinalZone;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Replication {
    player: PlayerId,
    caster: u16,
    zone: FinalZone,
}

impl AccessPayload for Replication {
    fn source(self, _: &GameState) -> Option<crate::cards::CardId> {
        Some(self.zone.card())
    }

    fn player(self) -> PlayerId {
        self.player
    }

    fn actions(self, state: &GameState, _player: PlayerId, mut offer: impl FnMut(Action)) {
        let Some(crate::generated_rule_permissions::ArtifactCopy::ConjureCarriedCopy {allow_void,..})=self.zone.card().artifact_copy() else {return};
        let terrain = state.terrain_masks();
        for artifact in state.realm.equipment_of(self.caster) {
            let facings = CardinalDirection::ALL.map(Some);
            let facings: &[_] = if crate::casting::artifact::uses_facing(artifact.card) {
                &facings
            } else {
                &[None]
            };
            for region in REGIONS {
                if !allow_void && region==Region::Void {continue;}
                let mut squares = terrain.locations(region);
                if region == Region::Void {
                    squares |= terrain.void_overlap;
                }
                while squares != 0 {
                    let sq = squares.trailing_zeros() as u8;
                    squares &= squares - 1;
                    for &facing in facings {
                        offer(Action::ChoosePlacement {
                            placement: Some(Placement::ArtifactCopy {
                                artifact_id: artifact.id,
                                dest: Loc { sq, region },
                                facing,
                            }),
                        });
                    }
                }
            }
        }
    }
}

pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: EffectCtx,
    zone: FinalZone,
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
    crate::ecs::snapshot::cast_route(ctx.source_card, "Native", "replication::respond");
    if let Some(caster) = ctx.source_unit
        && state.next_id != 0
        && state.remaining_artifact_slots() != 0
        && state.realm.equipment_of(caster).next().is_some()
    {
        state.spell_prompts.replication = Some(AccessPrompt::new(
            state,
            Replication {
                player: ctx.controller,
                caster,
                zone,
            },
        ));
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
    let Action::ChoosePlacement {
        placement: Some(Placement::ArtifactCopy {
            artifact_id,
            dest,
            facing,
        }),
    } = action
    else {
        return Err("choose a carried artifact and a location for Replication");
    };
    let prompt = state.spell_prompts.replication.as_ref().expect("pending Replication");
    let replication = prompt.payload();
    let source = state
        .realm
        .equipment_of(replication.caster)
        .find(|artifact| artifact.id == artifact_id)
        .ok_or("artifact is not carried by the caster")?;
    let card = source.card;
    let crate::generated_rule_permissions::ArtifactCopy::ConjureCarriedCopy {allow_void,enter_tapped}=replication.zone.card().artifact_copy().ok_or("missing copy rule")?;
    if !allow_void && dest.region==Region::Void {return Err("invalid destination")};
    let entry = SpawnPlan::prepare(
        state,
        NewEntity::Artifact(Artifact {
            id: 0,
            card,
            owner: player,
            controller: player,
            sq: dest.sq,
            region: dest.region,
            carried_by: None,
            tapped: enter_tapped,
            facing: facing.map_or(0, crate::casting::artifact::facing_index),
        }),
    )
    .map_err(|_| "invalid Replication entry")?;
    AccessPrompt::complete(
        &mut state.spell_prompts.replication,
        player,
        action,
        "illegal Replication choice",
    )?;
    crate::casting::artifact::enter::<TRACE, R>(state, entry, dest, true, registry, trace);
    replication.zone.after_deaths(state);
    Ok(())
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(spell) = state.spell_prompts.replication.take() {
        spell.payload().zone.transfer(state);
    }
}
