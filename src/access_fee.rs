//! Bureau of Occult Control: "Players must pay (2) to access a collection or cemetery."
//! Its FAQ: access happens when a card would leave either zone, and one payment covers the whole effect.

use crate::state::{GameState, PlayerId};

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
