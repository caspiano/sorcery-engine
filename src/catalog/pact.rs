use crate::ecs::frame::FrameId;
use crate::ecs::prompt::PromptFrame;
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit, lose_avatar_life};
use crate::engine::{Action, check_state_based_with};
use crate::state::{GameState, Phase, PlayerId};
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Pact {
    pub(crate) player: PlayerId,
    owner: PlayerId,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "std::ops::Not::not"))]
    copied: bool,
    ctx: EffectCtx,
    site_caster: Option<crate::casting::site_spellcaster::SiteCaster>,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    artifact_caster: Option<u16>,
    #[cfg_attr(feature = "ecs-replay", serde(skip))]
    frame: Option<FrameId>,
}

#[derive(Clone, Debug)]
pub(crate) struct PactPrompt(Box<PromptFrame<Pact, bool>>);

impl PactPrompt {
    pub(crate) fn player(&self) -> PlayerId {
        self.0.chooser()
    }

    pub(crate) fn actions(&self, player: PlayerId, out: &mut Vec<Action>) {
        out.extend(
            self.0
                .choices(player)
                .iter()
                .map(|&sacrifice| Action::ChooseSacrifice { sacrifice }),
        );
    }
}

#[cfg(feature = "ecs-replay")]
impl serde::Serialize for PactPrompt {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Snapshot<'a> {
            #[serde(flatten)]
            pact: Pact,
            frame: &'a PromptFrame<Pact, bool>,
        }
        Snapshot {
            pact: self.0.continuation(),
            frame: &self.0,
        }
        .serialize(serializer)
    }
}

pub(crate) fn start(
    state: &mut GameState,
    ctx: EffectCtx,
    owner: PlayerId,
    site_caster: Option<crate::casting::site_spellcaster::SiteCaster>,
    copied: bool,
) {
    let pact = Pact {
        player: ctx.controller,
        owner,
        copied,
        ctx,
        site_caster,
        artifact_caster: None,
        frame: None,
    };
    open(state, pact);
}

pub(crate) fn start_with_artifact(
    state: &mut GameState, ctx: EffectCtx, owner: PlayerId, artifact: u16, copied: bool,
) {
    open(state, Pact {
        player: ctx.controller, owner, copied, ctx, site_caster: None,
        artifact_caster: Some(artifact), frame: None,
    });
}

fn open(state: &mut GameState, pact: Pact) {
    #[cfg(feature = "ecs-replay")]
    crate::ecs::snapshot::cast_route(pact.ctx.source_card, "Native", "PactPrompt");
    let mut choices = SmallVec::from_slice(&[false]);
    if pact.can_sacrifice(state) {
        choices.push(true);
    }
    let ids = state.frame_ids;
    let frame = PromptFrame::new(ids, pact.player, pact, choices);
    state.frame_ids = frame.ids();
    state.pact = Some(PactPrompt(Box::new(frame)));
}

impl Pact {
    pub(crate) fn finish_spell(self, state: &mut GameState) {
        if !self.copied {
            state.put_in_cemetery(self.owner, self.ctx.source_card);
        }
    }

    fn can_sacrifice(self, state: &GameState) -> bool {
        self.site_caster
            .is_some_and(|caster| caster.still_present(state, self.player))
            || self.artifact_slot(state).is_some()
            || self
                .ctx
                .source_unit
                .and_then(|id| state.unit_index(id))
                .is_some_and(|index| {
                    let unit = &state.units[index];
                    !unit.is_avatar && !unit.marked_for_death && unit.controller == self.player
                })
    }

    fn artifact_slot(self, state: &GameState) -> Option<usize> {
        let id = self.artifact_caster?;
        state.artifacts.iter().position(|artifact| {
            artifact.id == id && state.artifact_controller(artifact) == Some(self.player)
        })
    }

    pub(crate) fn start_draw(self, state: &mut GameState) {
        use crate::resolution::declared_draw::{self, Completion};
        let Some(crate::generated_rule_permissions::SpellSequence::SacrificeCasterOrLoseHalf{draw,..})=self.ctx.source_card.spell_sequence() else{unreachable!("generated sacrifice")};
        declared_draw::start_with_frame(
            state,
            self.player,
            self.ctx.source_card,
            draw,
            if self.copied { Completion::Resume } else { Completion::ResolveSpell { owner: self.owner } },
            self.frame,
        );
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    action: Action,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let prompt = state.pact.as_ref().expect("Pact pending");
    if player != prompt.player() {
        return Err("waiting for Pact controller");
    }
    let Action::ChooseSacrifice { sacrifice } = action else {
        return Err("illegal Pact choice");
    };
    if sacrifice && !prompt.0.continuation().can_sacrifice(state) {
        return Err("illegal Pact choice");
    }
    if sacrifice
        && let Some(index) = prompt.0.continuation().artifact_slot(state)
    {
        let artifact = state.artifacts[index];
        if !state.artifact_is_token(&artifact) {
            state.reserve_cemetery(artifact.owner, 1)
                .map_err(|_| "cannot reserve Pact sacrifice")?;
        }
    }
    state
        .pact
        .as_mut()
        .expect("Pact pending")
        .0
        .accept(player, &sacrifice)
        .map_err(|_| "illegal Pact choice")?;
    let (id, mut pact) = state
        .pact
        .take()
        .expect("accepted Pact prompt")
        .0
        .finish_with_id();
    pact.frame = Some(id);
    match sacrifice {
        false => {
            let life = state.avatar_of(player).map_or(0, |avatar| avatar.life);
            if life == 0 {
                pact.finish_spell(state);
                return Ok(());
            }
            let Some(crate::generated_rule_permissions::SpellSequence::SacrificeCasterOrLoseHalf{round_up,..})=pact.ctx.source_card.spell_sequence() else{unreachable!("generated sacrifice")};
            lose_avatar_life(state, player, life / 2 + if round_up { life % 2 } else { 0 });
        }
        true => {
            if let Some(caster) = pact.site_caster {
                if let Some((card, owner)) = crate::effects::take_site_as_rubble::<TRACE>(
                    state, caster.sq, player, true, trace,
                ) {
                    state.put_in_cemetery(owner, card);
                }
            } else if let Some(index) = pact.artifact_slot(state) {
                use crate::ecs::lifecycle::{ArtifactDestination, ArtifactOrder, remove_artifact_at};
                remove_artifact_at(state, index, ArtifactDestination::Cemetery, ArtifactOrder::KeepOrder)
                    .expect("reserved Pact sacrifice");
            } else {
                let caster = pact.ctx.source_unit.expect("sacrificeable caster");
                let index = state.unit_index(caster).expect("sacrificeable caster");
                state.units[index].request_sacrifice();
            }
            check_state_based_with::<TRACE, R>(state, registry, trace);
            if state.phase == Phase::Over {
                pact.finish_spell(state);
                return Ok(());
            }
            if state.death_flow.is_some() {
                crate::resolution::death::suspend_caller(
                    state,
                    id,
                    crate::resolution::death::Continuation::Pact(pact),
                );
                return Ok(());
            }
        }
    }
    pact.start_draw(state);
    Ok(())
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(prompt) = state.pact.take() {
        prompt.0.continuation().finish_spell(state);
    }
}
