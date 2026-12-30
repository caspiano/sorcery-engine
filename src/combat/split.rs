//! A split strike has one pool of power and one use of each carried Lance.
//! The controller declares the shares first, then orders damage modifiers.

use super::{Battle, Response};
use crate::damage::modify::{self, DamageModifier};
use crate::engine::Action;
use crate::state::{GameState, Unit};
use std::ops::RangeInclusive;

impl Battle {
    /// Count the bonuses still owed to units directly. The combined power
    /// can saturate, so subtracting base power from it loses information.
    fn reserved_for_units(&self, state: &GameState) -> Option<i16> {
        self.combat_site?;
        let bonus = crate::catalog::lance::bonus(state, self.attacker?);
        let assigned = self
            .assignments
            .iter()
            .map(|&(_, amount)| amount)
            .sum::<i16>();
        Some((bonus - assigned).max(0))
    }

    pub(super) fn can_assign_site(&self, state: &GameState) -> bool {
        self.reserved_for_units(state) == Some(0)
    }

    /// The final unit must accept any points that cannot go to a site.
    /// Earlier units can leave those points for the next one.
    pub(super) fn allocation_amounts(
        &self,
        state: &GameState,
        fighters: usize,
        remaining: i16,
    ) -> RangeInclusive<i16> {
        let mut min = 1;
        if fighters == self.assignments.len() + 1 {
            min = min.max(self.reserved_for_units(state).unwrap_or(0));
        }
        min..=remaining
    }

    pub(super) fn lance_choices(&self, artifact_id: u16) -> impl Iterator<Item = Action> {
        self.assignments
            .iter()
            .filter_map(move |&(unit_id, share)| {
                (share > 0).then_some(Action::ChooseDamageModifier {
                    unit_id,
                    modifier: DamageModifier::Artifact { artifact_id },
                })
            })
    }

    pub(super) fn assign_lance(&mut self, unit_id: u16) {
        let (_, share) = self
            .assignments
            .iter_mut()
            .find(|(id, _)| *id == unit_id)
            .expect("validated Lance share");
        *share -= 1;
        self.lance_targets.push(unit_id);
    }

    /// Remove each +1 from the declared shares. The ordinary damage pipeline
    /// will apply it, once, in the chosen order relative to other effects.
    pub(super) fn choose_lance_share(
        &mut self,
        state: &GameState,
        attacker: &Unit,
        first_strike: bool,
    ) -> bool {
        for (lance, bonus) in
            crate::catalog::lance::bonuses(state, attacker.id).skip(self.lance_targets.len())
        {
            debug_assert_eq!(bonus, 1, "Codex Lance adds one damage");
            let mut eligible = self.assignments.iter().filter(|(_, amount)| *amount > 0);
            let &(first, _) = eligible.next().expect("Lance bonus reserved for a unit");
            if eligible.next().is_some()
                && self.assignments.iter().any(|&(target, amount)| {
                    amount > 0 && modify::lance_order_matters(state, attacker, target)
                })
            {
                self.response = Response::AssignLance {
                    artifact_id: lance.id,
                    first_strike,
                };
                return true;
            }
            self.assign_lance(first);
        }
        false
    }
}
