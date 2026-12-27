//! Warp Spasm binds a minion at resolution. Its delayed triggers retain
//! the spell occurrence and controller even after the card leaves the stack.
use crate::catalog::book_of_blessings::Deferred;
use crate::cards::CardId;
use crate::ecs::access::{AccessPayload, AccessPrompt};
use crate::effects::{HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, check_state_based_with};
use crate::state::{GameState, PlayerId, Unit};
use crate::unit_magic::FinalZone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KillTriggerPolicy {
    UntapAttacker,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Effect {
    pub source_id: u16,
    pub unit_id: u16,
    pub controller: PlayerId,
    pub card: CardId,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Choice {
    controller: PlayerId,
    card: CardId,
    zone: FinalZone,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Deferred::is_empty"))]
    blessings: Deferred,
}

fn eligible(unit: &Unit, player: PlayerId) -> bool {
    !unit.is_avatar && unit.controller == player && !unit.marked_for_death
}

impl AccessPayload for Choice {
    fn player(self) -> PlayerId {
        self.controller
    }
    fn actions(self, state: &GameState, player: PlayerId, mut offer: impl FnMut(Action)) {
        for u in state.units.iter().filter(|u| eligible(u, player)) {
            offer(Action::ChooseUnit { unit_id: u.id });
        }
    }
}

pub(crate) fn start<const TRACE: bool>(
    state: &mut GameState,
    controller: PlayerId,
    card: CardId,
    zone: FinalZone,
    blessings: Deferred,
    trace: &mut Vec<TraceHit>,
) {
    if TRACE {
        trace.push(TraceHit {
            card,
            controller,
            hook_kind: HookKind::Cast,
        });
    }
    #[cfg(feature = "ecs-replay")]
    crate::ecs::snapshot::cast_route(card, "Native", "warp::respond");
    if !state.units.iter().any(|u| eligible(u, controller)) {
        zone.transfer(state);
        return;
    }
    state.warp_choice = Some(AccessPrompt::new(
        state,
        Choice {
            controller,
            card,
            zone,
            blessings,
        },
    ));
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let illegal = "choose an allied minion for Warp Spasm";
    let Action::ChooseUnit { unit_id } = action else {
        return Err(illegal);
    };
    let index = state.unit_index(unit_id).ok_or(illegal)?;
    if !eligible(&state.units[index], player) || state.next_id == 0 {
        return Err(illegal);
    }
    let choice = state
        .warp_choice
        .as_ref()
        .expect("pending Warp Spasm")
        .payload();
    AccessPrompt::complete(&mut state.warp_choice, player, action, illegal)?;
    choice.blessings.ward_chosen::<TRACE>(state, player, unit_id, trace);
    let source_id = state.alloc_id();
    state.warps.push(Effect {
        source_id,
        unit_id,
        controller: player,
        card: choice.card,
    });
    check_state_based_with::<TRACE, R>(state, registry, trace);
    choice.zone.after_deaths(state);
    Ok(())
}

/// Strike credit is local to the first scan of this pass. Nested deaths
/// triggered by an unrelated effect must not re-use the attacker's credit.
#[derive(Default, Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct StrikeCredit {
    pub attacker: u16,
    pub damaged: smallvec::SmallVec<[u16; 4]>,
}
