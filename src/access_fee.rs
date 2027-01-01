//! Bureau of Occult Control: "Players must pay (2) to access a collection or cemetery."
//! Its FAQ: access happens when a card would leave either zone, and one payment covers the whole effect.

use crate::cards::CardId;
use crate::cemetery::Access;
use crate::engine::Action;
use crate::state::{GameState, PlayerId};
use crate::turn::order::TriggerOrder;
use smallvec::SmallVec;

/// Shows that whoever moves a card out of a collection or cemetery has settled the fee.
/// Every removal asks for one, so each card has to charge or name the earlier step that did.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fee(());

impl Fee {
    /// The same effect paid at an earlier step: in a cast's price, at a payment prompt or for its first card.
    pub(crate) const PAID: Self = Self(());
    /// The engine follows a card that an effect has already moved.
    pub(crate) const NO_ACCESS: Self = Self(());
}

impl GameState {
    /// Whether `player` can pay `price` and the fee together. Nobody has mana on an opponent's turn.
    pub(crate) fn can_pay_access(&self, player: PlayerId, price: u16) -> bool {
        match u16::from(crate::collection::access_cost(self)) {
            0 => true,
            fee => self.available_mana(player) >= price.saturating_add(fee),
        }
    }

    /// Charge the fee once for the whole effect, or leave both piles closed to it.
    pub(crate) fn pay_access(&mut self, player: PlayerId) -> Option<Fee> {
        if !self.can_pay_access(player, 0) {
            return None;
        }
        self.record_mana_spent(player, u16::from(crate::collection::access_cost(self)));
        Some(Fee::PAID)
    }
}

// The FAQ: "The (2) is paid when the ability which would 'access' cards is put on the storyline."
// Every window of simultaneous triggers asks here, after its triggers are ordered and before the
// first one resolves. An ability alone on the storyline resolves at once, and pays as it does.

/// A trigger that keeps its controller's answer until it resolves.
pub(crate) trait Accesses {
    /// The card whose ability can take cards from either pile, while nobody has answered for it.
    /// "You may choose not to pay the (2) and resolve the rest of the effect", so an ability that
    /// may turn out to take nothing asks too.
    fn unanswered(&self, state: &GameState) -> Option<CardId>;
    fn answer(&mut self, paid: bool);
}

pub(crate) const PAYMENTS: [Action; 2] = [Action::ChoosePayment { pay: true }, Action::ChoosePayment { pay: false }];

/// The next declared trigger to pay for. One that is free, or that its controller can't afford, needs no question.
pub(crate) fn ask<'a, T: Accesses + 'a>(
    state: &GameState, queues: impl IntoIterator<Item = (PlayerId, &'a mut [T])>,
) -> Option<(PlayerId, &'a mut T)> {
    let queues: SmallVec<[_; 2]> = queues.into_iter().collect();
    if queues.iter().map(|(_, declared)| declared.len()).sum::<usize>() < 2 {
        return None;
    }
    queues.into_iter().find_map(|(player, declared)| {
        let access = state.cemetery_access(player);
        let trigger = declared.iter_mut().find_map(|trigger| {
            trigger.unanswered(state)?;
            match access {
                Access::Offer(_) => return Some(trigger),
                Access::Free => trigger.answer(true),
                Access::Unavailable => trigger.answer(false),
            }
            None
        })?;
        Some((player, trigger))
    })
}

/// Record the answer to [`ask`] and charge it at once.
pub(crate) fn pay<'a, T: Accesses + 'a>(
    state: &mut GameState, queues: impl IntoIterator<Item = (PlayerId, &'a mut [T])>, pay: bool,
) {
    let (player, trigger) = ask(state, queues).expect("a trigger to pay for");
    trigger.answer(pay && state.pay_access(player).is_some());
}

/// The card whose payment [`ask`] is waiting for.
pub(crate) fn paying_for<T: Accesses + Copy, const N: usize>(
    state: &GameState, order: &TriggerOrder<T, N>,
) -> Option<CardId> {
    order.declared().iter().find_map(|trigger| trigger.unanswered(state))
}

impl GameState {
    /// Resolve an ability with the answer its controller gave when it was declared.
    pub(crate) fn with_answer(&mut self, paid: Option<bool>, resolve: impl FnOnce(&mut Self)) {
        if paid.is_some() {
            self.minion_triggers.paid = paid;
        }
        resolve(self);
        if paid.is_some() {
            self.minion_triggers.paid = None;
        }
    }

    /// What a resolving ability may do with either pile. The declared answer covers that one ability.
    pub(crate) fn resolving_access(&mut self, player: PlayerId) -> Access {
        match self.minion_triggers.paid {
            None => self.cemetery_access(player),
            Some(paid) => {
                self.minion_triggers.paid = None;
                if paid { Access::Free } else { Access::Unavailable }
            }
        }
    }
}
