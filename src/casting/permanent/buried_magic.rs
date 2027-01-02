//! A Genesis cast consumes a physical spell from either cemetery.
use crate::game::ActionError;
use crate::engine::PromptReply;
use super::{MagicPayment, PrivateSpell, magic_declarations};
use crate::{
    cards::{CardId, CardType, Rarity},
    effects::{ScriptRegistry, TraceHit},
    engine::Action,
    state::{GameState, PlayerId},
    unit_magic::{MagicRequest, PreparedMagic},
};

use crate::summon::{Arrival, EntryBatch};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Genesis {
    either_cemetery:bool,
    pub(crate) choice: Option<(PlayerId, u16)>,
    pub(crate) entry: Option<Box<(EntryBatch, Option<Arrival>)>>,
    spell: Option<(PlayerId, CardId)>,
}

pub(crate) fn choice(state: &GameState) -> Option<(PlayerId, u16)> {
    state.buried_magic.last()?.choice
}

impl Genesis {
    fn finish(self, state: &mut GameState) -> Option<Box<(EntryBatch, Option<Arrival>)>> {
        if let Some((owner, card)) = self.spell {
            state.players[owner as usize].banished.push(card);
        }
        self.entry
    }
}

pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    while !state.buried_magic.is_empty()
        && state.phase != crate::state::Phase::Over
        && !state.interrupts(crate::storyline::Flow::BuriedMagic)
    {
        let frame = state.buried_magic.pop().unwrap();
        if let Some(entry) = frame.finish(state) {
            let (batch, arrival) = *entry;
            batch.after_genesis::<TRACE, R>(arrival, state, registry, trace);
        }
    }
}

pub(crate) fn cancel(state: &mut GameState) {
    while let Some(frame) = state.buried_magic.pop() {
        if let Some(entry) = frame.finish(state) {
            entry.0.finish_canceled(state);
        }
    }
}

pub(crate) fn start(
    state: &mut GameState,
    player: PlayerId,
    caster: u16,
    either_cemetery:bool,
    registry: &impl ScriptRegistry,
) {
    let mut choices = Vec::new();
    enumerate(state, player, caster,either_cemetery, registry, &mut choices);
    if choices.len() > 1 {
        state.buried_magic.push(Genesis {
            either_cemetery,
            choice: Some((player, caster)),
            entry: None,
            spell: None,
        });
    }
}

pub(crate) fn offer(
    state: &GameState,
    player: PlayerId,
    caster: u16,
    registry: &impl ScriptRegistry,
    out: &mut Vec<Action>,
) {
    if let Some(active)=state.buried_magic.last(){
        enumerate(state,player,caster,active.either_cemetery,registry,out);
    }
}
fn enumerate(state:&GameState,player:PlayerId,caster:u16,either_cemetery:bool,registry:&impl ScriptRegistry,out:&mut Vec<Action>){
    for (owner, cemetery) in state.accessible_cemeteries(player, either_cemetery) {
        for (cemetery_idx, &card) in cemetery.iter().enumerate() {
            let def = card.def();
            if def.card_type != CardType::Magic
                || def.rarity != Rarity::Ordinary
                || state.spell_prohibited(card)
            {
                continue;
            }
            let spell = PrivateSpell {
                owner,
                card,
                caster,
                lends_spellcaster: false,
            };
            magic_declarations(
                state,
                player,
                spell,
                MagicPayment::Cemetery,
                registry,
                |origin, target| {
                    out.push(Action::CastBuriedMagic {
                        owner,
                        cemetery_idx,
                        card,
                        origin,
                        target,
                    });
                },
            );
        }
    }
    out.push(Action::DeclineBuriedMagic);
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), ActionError> {
    let (chooser, caster) = choice(state).ok_or(ActionError::InvalidChoice("no cemetery cast pending"))?;
    if chooser != player {
        return Err(ActionError::InvalidChoice("wrong cemetery caster"));
    }
    if action == Action::DeclineBuriedMagic {
        state.buried_magic.last_mut().unwrap().choice = None;
        return Ok(());
    }
    let Action::CastBuriedMagic {
        owner,
        cemetery_idx,
        card,
        origin,
        target,
    } = action
    else {
        return Err(ActionError::InvalidChoice("choose a cemetery spell or decline"));
    };
    let mut choices = Vec::new();
    offer(state, player, caster, registry, &mut choices);
    if !choices.contains(&action) {
        return Err(ActionError::InvalidChoice("illegal cemetery cast"));
    }
    let mut request =
        MagicRequest::from_cast_target(caster, target).ok_or(ActionError::InvalidChoice("invalid magic target"))?;
    request.origin = origin;
    let cast = PreparedMagic::prepare(state, player, card, request, MagicPayment::Cemetery)?;
    cast.reserve_cemetery(state, owner, registry)?;
    let frame = state.buried_magic.last_mut().unwrap();
    frame.choice = None;
    frame.spell = Some((owner, card));
    state.players[owner as usize].remove_cemetery_card(cemetery_idx, crate::access_fee::Fee::PAID);
    let cost = cast.cost_as_played();
    cast.cast_held::<TRACE, R>(state, owner, registry, trace);
    crate::catalog::equipment_rules::record_bearer_magic_cast(state, caster);
    crate::catalog::equipment_rules::level_artifacts_at_cost(state, player, cost);
    Ok(())
}
