//! Public, turn-limited permission to cast particular discarded occurrences.

use crate::cards::CardId;
use crate::effects::{HookKind, TraceHit};
use crate::state::{GameState, Phase, PlayerId};

pub(crate) fn discard<const TRACE: bool>(
    state: &mut GameState,
    source: CardId,
    defender: PlayerId,
    count: usize,
    trace: &mut Vec<TraceHit>,
) {
    let destination = state.cemetery_destination();
    let seat = &mut state.players[usize::from(defender)];
    for _ in 0..count {
        let Some(card) = seat.take_spellbook_top() else {
            break;
        };
        if let Some(index) = destination.place(seat, card) {
            seat.plundered_cemetery.push(index);
        }
        if TRACE {
            trace.push(TraceHit {
                card,
                controller: defender,
                hook_kind: HookKind::SpellbookDiscard { source },
            });
        }
    }
}

impl GameState {
    pub fn plundered_spell_at(&self, player: PlayerId, index: usize) -> Option<CardId> {
        let defender = self.players.get(usize::from(1u8.checked_sub(player)?))?;
        (self.phase == Phase::Main
            && self.active_player == player
            && defender.plundered_cemetery.contains(&index))
        .then(|| defender.cemetery.get(index).copied())
        .flatten()
    }
}
