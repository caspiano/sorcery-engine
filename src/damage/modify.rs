//! Effects that change how much damage a hit deals, before damage prevention.
//!
//! The active player applies all of their modifiers in an order they choose,
//! then the other player does the same. A redirection is a modifier too, so
//! `redirect` runs both and asks for an order whenever it matters.

use crate::cards::CardId;
use crate::catalog::{artifacts_avatars, equipment_rules, minion_conditions, site_modifiers};
use crate::damage::redirect::Hit;
use crate::state::{Artifact, GameState, PlayerId, Site};

/// The source of one amount modifier. Each source applies once per hit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize, serde::Deserialize))]
pub enum DamageModifier {
    Unit { unit_id: u16 },
    Artifact { artifact_id: u16 },
    /// Each spell can double a hit once, before or after other replacements.
    CriticalStrike { copy: u8 },
    /// An effect left on an area by the site that entered at this time.
    Area { card: CardId, entered_at: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Op {
    Increase(i16),
    Multiply(i16),
    AtLeast(i16),
    AtMost(i16),
}

impl Op {
    fn apply(self, amount: i16) -> i16 {
        match self {
            Self::Increase(n) => amount.saturating_add(n),
            Self::Multiply(n) => amount.saturating_mul(n),
            Self::AtLeast(n) => amount.max(n),
            Self::AtMost(n) => amount.min(n),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Modifier {
    pub(crate) source: DamageModifier,
    op: Op,
}

impl Modifier {
    pub(crate) fn apply(self, amount: i16) -> i16 {
        self.op.apply(amount)
    }
}

pub(crate) type Modifiers = smallvec::SmallVec<[Modifier; 4]>;

/// Record next-strike effects before spending them for the whole strike event.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Strike {
    pub(crate) player: PlayerId,
    doublings: u8,
    /// Each bit selects one of the bearer's active Lances for this share.
    lances: u16,
}

impl Strike {
    pub(crate) fn unit(state: &GameState, player: PlayerId, lances: bool) -> Self {
        Self {
            player,
            doublings: state.immediate_magic.strike_doublings[usize::from(player)],
            lances: if lances { u16::MAX } else { 0 },
        }
    }

    pub(crate) fn split(state: &GameState, player: PlayerId, targets: &[u16], recipient: u16) -> Self {
        const { assert!(crate::state::ARTIFACT_CAPACITY <= u16::BITS as usize); }
        let mut strike = Self::unit(state, player, false);
        for (index, &id) in targets.iter().enumerate() {
            if id == recipient {
                strike.lances |= 1 << index;
            }
        }
        strike
    }

    /// A site can strike, but it isn't an ally (§8) and has no equipment.
    pub(crate) fn site(site: &Site) -> Self {
        Self { player: site.controller, doublings: 0, lances: 0 }
    }

    pub(crate) fn has_modifiers(self) -> bool {
        self.doublings > 0 || self.lances != 0
    }
}

/// The unit dealing a hit, if any, and any strike-specific replacement effects.
#[derive(Clone, Copy)]
pub(crate) struct Origin {
    pub(crate) unit: Option<u16>,
    pub(crate) strike: Option<Strike>,
}

/// An artifact that nobody controls applies for its owner.
fn artifact_player(state: &GameState, artifact: &Artifact) -> PlayerId {
    state.artifact_controller(artifact).unwrap_or(artifact.owner)
}

/// The modifiers `player` applies to this hit at its current recipient.
pub(crate) fn collect(state: &GameState, hit: &Hit, origin: Origin, player: PlayerId) -> Modifiers {
    let mut found = Modifiers::new();
    // A strike for zero is still a strike (Smoldering Hollow and Panpipes FAQs).
    if hit.amount < 0 || (hit.amount == 0 && origin.strike.is_none()) {
        return found;
    }
    let unit = |id| state.unit_index(id).map(|index| &state.units[index]);
    let Some(recipient) = unit(hit.recipient) else { return found };
    let mut add = |controller, source, op| {
        if controller == player {
            found.push(Modifier { source, op });
        }
    };
    let artifact = |artifact: &Artifact| DamageModifier::Artifact { artifact_id: artifact.id };

    // The Hollow's FAQ measures the area before any redirection.
    let struck = unit(hit.struck).unwrap_or(recipient);
    for increase in site_modifiers::damage_increases(state, struck) {
        let source = DamageModifier::Area { card: increase.card, entered_at: increase.entered_at };
        add(increase.controller, source, Op::Increase(increase.amount));
    }
    if origin.strike.is_none() {
        for (source, factor) in minion_conditions::nonstrike_factors(state, recipient) {
            add(source.controller, DamageModifier::Unit { unit_id: source.id }, Op::Multiply(factor));
        }
    }
    // A site can strike too, and then no unit deals the damage.
    let dealer = origin.unit.and_then(unit);
    if let Some(dealer) = dealer {
        for (pipes, minimum) in artifacts_avatars::damage_minimums(state, dealer) {
            add(artifact_player(state, pipes), artifact(pipes), Op::AtLeast(minimum));
        }
    }
    if let Some(strike) = origin.strike {
        if strike.lances != 0 && let Some(dealer) = dealer {
            for (index, (lance, amount)) in crate::catalog::lance::bonuses(state, dealer.id).enumerate() {
                if strike.lances & (1 << index) != 0 {
                    add(strike.player, artifact(lance), Op::Increase(amount));
                }
            }
        }
        for copy in 0..strike.doublings {
            add(strike.player, DamageModifier::CriticalStrike { copy }, Op::Multiply(2));
        }
        if let Some(dealer) = dealer {
            for bearer in [dealer, recipient] {
                for weapon in artifacts_avatars::strike_doublers(state, bearer) {
                    add(bearer.controller, artifact(weapon), Op::Multiply(2));
                }
            }
        }
        // The strike happens where the struck unit is, even if another unit takes the damage.
        for (mask, factor) in equipment_rules::strike_factors(state, struck) {
            add(artifact_player(state, mask), artifact(mask), Op::Multiply(factor));
        }
        if let Some(dealer) = dealer {
            for (harp, cap) in equipment_rules::strike_caps(state, dealer) {
                add(artifact_player(state, harp), artifact(harp), Op::AtMost(cap));
            }
        }
    }
    found
}

/// Assigning a +1 to a different share only changes the result when an
/// earlier or concurrent replacement can change its value. Later modifiers
/// see the same sum either way.
pub(crate) fn lance_order_matters(state: &GameState, attacker: &crate::state::Unit, recipient: u16) -> bool {
    let origin = Origin {
        unit: Some(attacker.id),
        strike: Some(Strike::unit(state, attacker.controller, false)),
    };
    let hit = Hit::direct(recipient, 1);
    [state.active_player, 1 - state.active_player].into_iter()
        .filter(|&player| player == state.active_player || player == attacker.controller)
        .any(|player| collect(state, &hit, origin, player).iter().any(|modifier| !matches!(modifier.op, Op::Increase(_))))
}

/// The least and greatest damage that any order of these modifiers can produce.
/// Every operation preserves the order of its inputs, so extending only the
/// extremes of each partial order is enough.
pub(crate) fn bounds(amount: i16, modifiers: &[Modifier]) -> (i16, i16) {
    if modifiers.len() < 2 {
        let amount = modifiers.iter().fold(amount, |amount, modifier| modifier.apply(amount));
        return (amount, amount);
    }
    // Identical operations are interchangeable, so count them instead of permuting them.
    let mut kinds = smallvec::SmallVec::<[(Op, usize); 4]>::new();
    for modifier in modifiers {
        match kinds.iter_mut().find(|(op, _)| *op == modifier.op) {
            Some((_, count)) => *count += 1,
            None => kinds.push((modifier.op, 1)),
        }
    }
    let states = kinds.iter().map(|(_, count)| count + 1).product();
    let mut reached = vec![(i16::MAX, i16::MIN); states];
    reached[0] = (amount, amount);
    for index in 0..states {
        let (low, high) = reached[index];
        let mut stride = 1;
        for &(op, count) in &kinds {
            if index / stride % (count + 1) < count {
                let next = &mut reached[index + stride];
                *next = (next.0.min(op.apply(low)), next.1.max(op.apply(high)));
            }
            stride *= count + 1;
        }
    }
    reached[states - 1]
}

/// Whether the realm holds enough modifiers for their order to matter.
pub(crate) fn may_need_order(state: &GameState) -> bool {
    let artifacts = state.artifacts.iter().filter(|artifact| {
        artifacts_avatars::modifies_damage(artifact.card) || equipment_rules::modifies_strikes(artifact.card)
    });
    let units = state.units.iter().filter(|unit| {
        minion_conditions::nonstrike_factor(state, unit).is_some()
            || crate::ecs::animation::form(state, unit.id)
                .is_some_and(|form| artifacts_avatars::modifies_damage(form.artifact.card))
    });
    site_modifiers::damage_increase_count(state) + artifacts.count() + units.count() >= 2
}

impl Hit {
    /// Apply every modifier without asking. Callers that cannot wait for a
    /// choice use the order that suits the player applying the modifiers:
    /// the most damage to an enemy, the least to an ally.
    pub(crate) fn settle(&mut self, state: &GameState, origin: Origin) {
        if self.settled {
            return;
        }
        self.settled = true;
        let Some(index) = state.unit_index(self.recipient) else { return };
        let defender = state.units[index].controller;
        for player in [state.active_player, 1 - state.active_player] {
            let (low, high) = bounds(self.amount, &collect(state, self, origin, player));
            self.amount = if player == defender { low } else { high };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brute(amount: i16, ops: &[Op]) -> Vec<i16> {
        if ops.is_empty() {
            return vec![amount];
        }
        (0..ops.len())
            .flat_map(|index| {
                let mut rest = ops.to_vec();
                let op = rest.remove(index);
                brute(op.apply(amount), &rest)
            })
            .collect()
    }

    #[test]
    fn bounds_match_every_order_of_up_to_five_modifiers() {
        let kinds = [Op::Increase(1), Op::Multiply(2), Op::AtLeast(2), Op::AtMost(2)];
        for length in 0..=5u32 {
            for code in 0..kinds.len().pow(length) {
                let ops: Vec<Op> = (0..length)
                    .map(|place| kinds[code / kinds.len().pow(place) % kinds.len()])
                    .collect();
                let modifiers: Vec<Modifier> = ops
                    .iter()
                    .map(|&op| Modifier { source: DamageModifier::Unit { unit_id: 0 }, op })
                    .collect();
                for amount in 1..=5 {
                    let all = brute(amount, &ops);
                    let expected = (*all.iter().min().unwrap(), *all.iter().max().unwrap());
                    assert_eq!(bounds(amount, &modifiers), expected, "{amount} {ops:?}");
                }
            }
        }
    }
}
