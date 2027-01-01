//! Which of the minions that one effect summons can enter. Their controller has to pay what each
//! costs extra, if they can. Only when they can't pay for all do they choose which ones enter.
use crate::cards::CardId;
use crate::engine::{Action, SiteSelection};
use crate::grid::{GRID_W, Loc, bit};
use crate::state::{GameState, PlayerId};
use smallvec::SmallVec;

/// A minion that could enter, and what it costs extra.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(super) struct Offer {
    pub(super) card: CardId,
    pub(super) dest: Loc,
    pub(super) cost: u8,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(super) struct Offers {
    minions: SmallVec<[Offer; GRID_W]>,
    mana: u16,
    room: usize,
}

impl Offers {
    /// `taken` minions already have their place in the realm, but haven't entered.
    pub(super) fn new(state: &GameState, player: PlayerId, taken: usize, minions: impl IntoIterator<Item = Offer>) -> Self {
        let (mana, room) = (state.available_mana(player), state.remaining_unit_slots().saturating_sub(taken));
        let minions = minions.into_iter().filter(|minion| room > 0 && u16::from(minion.cost) <= mana).collect();
        Self { minions, mana, room }
    }

    pub(super) fn sites(&self) -> u32 {
        self.minions.iter().fold(0, |mask, minion| mask | bit(minion.dest.sq))
    }

    /// Equal cards at one site are all the same to the player.
    pub(super) fn is_choice(&self) -> bool {
        let Some(first) = self.minions.first() else { return false };
        let cost: u16 = self.minions.iter().map(|minion| u16::from(minion.cost)).sum();
        (cost > self.mana || self.minions.len() > self.room)
            && self.minions.iter().any(|minion| (minion.card, minion.dest) != (first.card, first.dest))
    }

    /// Each minion has its own site, so a set of sites says which ones enter.
    fn by_site(&self) -> bool {
        self.sites().count_ones() as usize == self.minions.len()
    }

    /// The player can pay for the minions at `sites`, and then for none of the others.
    fn is_complete(&self, sites: u32) -> bool {
        let (mut cost, mut count, mut next) = (0, 0, u16::MAX);
        for minion in &self.minions {
            if sites & bit(minion.dest.sq) != 0 {
                cost += u16::from(minion.cost);
                count += 1;
            } else {
                next = next.min(minion.cost.into());
            }
        }
        cost <= self.mana && count <= self.room && (count == self.room || cost.saturating_add(next) > self.mana)
    }

    pub(super) fn actions(&self, out: &mut Vec<Action>) {
        if !self.by_site() {
            // Two cards share a site, so the player picks one minion at a time.
            for minion in &self.minions {
                let action = minion.action();
                if !out.contains(&action) {
                    out.push(action);
                }
            }
            return;
        }
        let all = self.sites();
        let mut sites = all;
        while sites != 0 {
            if self.is_complete(sites) {
                out.push(Action::ChooseSites { sites: SiteSelection::Subset(sites) });
            }
            sites = (sites - 1) & all;
        }
    }

    pub(super) fn accepts(&self, action: Action) -> bool {
        match action {
            Action::ChooseSites { sites: SiteSelection::Subset(sites) } => {
                self.by_site() && sites & !self.sites() == 0 && self.is_complete(sites)
            }
            _ => !self.by_site() && self.minions.iter().any(|minion| minion.action() == action),
        }
    }
}

impl Offer {
    pub(super) fn action(self) -> Action {
        Action::SummonRevealed { card: self.card, sq: self.dest.sq, region: self.dest.region }
    }
}
