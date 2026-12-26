use crate::cards::{CardId, CardType};
use crate::effects::{EffectCtx, HookKind, TraceHit};
use crate::random::{self, Continuation};
use crate::state::{CardBack, GameState, PlayerId};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct StolenSpell {
    pub(crate) imp: u16,
    pub(crate) owner: PlayerId,
    pub(crate) card: CardId,
}

pub(crate) fn owner_of_hand(ctx: EffectCtx) -> PlayerId {
    use crate::generated_rule_permissions::EntryChoice;
    match ctx.source_card.entry_choice() {
        Some(EntryChoice::StealRandomSpellUntilDeparture { opponent: true }) => 1 - ctx.controller,
        _ => ctx.controller,
    }
}

/// The ordinal in a random choice counts spells, skipping every site.
pub(crate) fn spell_slots(state: &GameState, owner: PlayerId) -> impl Iterator<Item = usize> + '_ {
    state.players[usize::from(owner)].hand.iter().enumerate().filter_map(|(index, card)| {
        (card.def().card_type != CardType::Site).then_some(index)
    })
}

pub(crate) fn genesis<const TRACE: bool>(
    state: &mut GameState,
    ctx: EffectCtx,
    trace: &mut Vec<TraceHit>,
) {
    if TRACE {
        trace.push(TraceHit {
            card: ctx.source_card,
            controller: ctx.controller,
            hook_kind: HookKind::Genesis,
        });
    }
    let victim = owner_of_hand(ctx);
    let count = spell_slots(state, victim).count();
    let choices: Vec<u16> = (0..count as u16).collect();
    if let Some(ordinal) =
        random::determine(state, ctx.controller, &choices, Continuation::Pith(ctx))
    {
        steal::<TRACE>(state, ctx, ordinal, trace);
    }
}

pub(crate) fn steal<const TRACE: bool>(
    state: &mut GameState,
    ctx: EffectCtx,
    ordinal: u16,
    trace: &mut Vec<TraceHit>,
) {
    let Some(imp) = ctx.source_unit else {
        return;
    };
    if state.unit_index(imp).is_none() {
        return;
    }
    let owner = owner_of_hand(ctx);
    let Some(index) = spell_slots(state, owner).nth(usize::from(ordinal)) else {
        return;
    };
    let card = state.players[owner as usize].remove_hidden_hand_card(
        index,
        |back| back != CardBack::Site,
        |card| card.def().card_type != CardType::Site,
    );
    state.pith_spells.push(StolenSpell { imp, owner, card });
    if TRACE {
        trace.push(TraceHit {
            card,
            controller: ctx.controller,
            hook_kind: HookKind::PithSteal { imp, owner },
        });
    }
}
