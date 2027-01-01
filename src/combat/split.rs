//! A split strike has one pool of power and one use of each carried Lance.
//! The controller declares the shares first, then orders damage modifiers.

use super::{Battle, Response};
use crate::damage::modify::{self, DamageModifier};
use crate::engine::Action;
use crate::state::{GameState, Unit};
use std::ops::RangeInclusive;

/// How much damage kills `target`. Anything beyond it is excess.
pub(super) fn damage_to_kill(state: &GameState, target: &Unit, lethal: bool) -> i16 {
    if crate::damage::prevention::is_lethal(state, target, lethal) {
        1
    } else {
        state.unit_defence(target).saturating_sub(target.damage)
    }
}

/// The least share of the attacker's strike that kills a defending minion.
fn damage_needed(state: &GameState, attacker: &Unit, target: &Unit) -> i16 {
    let lethal = state.unit_keywords(attacker).has(crate::cards::Keywords::LETHAL)
        || crate::catalog::minion_combat::is_lethal_against(state, attacker, target);
    damage_to_kill(state, target, lethal)
        .saturating_sub(super::strike_modifiers::bonus_against_unit(state, attacker, target))
        .max(1)
}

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
        fighters: &[u16],
        target: u16,
        remaining: i16,
    ) -> RangeInclusive<i16> {
        let mut min = 1;
        if fighters.len() == self.assignments.len() + 1 {
            min = min.max(self.reserved_for_units(state).unwrap_or(0));
        }
        let Some(attacker) = self.spills_excess(state) else { return min..=remaining };
        // Each defending minion gets enough to die before any damage is excess (FAQ, Stomping
        // Mammoth). An Avatar or a defending site can take any amount.
        let minion = |id: u16| state.unit_index(id).map(|i| &state.units[i]).filter(|unit| !unit.is_avatar);
        let needed = |id: u16| minion(id).map_or(0, |unit| damage_needed(state, attacker, unit));
        let short = self.assignments.iter().any(|&(id, amount)| amount < needed(id));
        let mut others = 0i16;
        let mut open_ended = self.combat_site.is_some();
        for &id in fighters {
            if id != target && !self.assignments.iter().any(|&(assigned, _)| assigned == id) {
                others = others.saturating_add(needed(id));
                open_ended |= minion(id).is_none();
            }
        }
        let spare = remaining.saturating_sub(others);
        let mut max = remaining;
        if minion(target).is_some() {
            let need = needed(target);
            if !open_ended { min = min.max(spare.min(need)); }
            max = if short { need } else { need.max(spare) };
        } else if short && !open_ended {
            min = min.max(spare);
        }
        min..=max.min(remaining).max(min)
    }

    /// The attacker, when its excess damage goes to its site.
    pub(super) fn spills_excess<'a>(&self, state: &'a GameState) -> Option<&'a Unit> {
        let attacker = &state.units[state.unit_index(self.attacker?)?];
        (self.declared_attack && crate::catalog::minion_restrictions::deals_excess_to_site(attacker)).then_some(attacker)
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

    /// The Lances whose bonus goes to this recipient.
    pub(super) fn lances_assigned(&self, state: &GameState, attacker: u16, recipient: u16) -> smallvec::SmallVec<[u16; 2]> {
        crate::catalog::lance::bonuses(state, attacker)
            .zip(&self.lance_targets)
            .filter(|(_, target)| **target == recipient)
            .map(|((lance, _), _)| lance.id)
            .collect()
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
