//! When a minion's own Stealth, Ward or Lance has a place among the triggers on its entry.
//!
//! The Codex changelog of 12 October makes them triggers "in the same timing window as Genesis
//! abilities", so their controller orders them like any others. Most entries don't need the
//! choice. The marks then come first.

use super::{Orders, Trigger};
use crate::cards::CardId;
use crate::catalog::minion_triggers::MinionTriggerRule;
use crate::grid::Loc;
use crate::sites::rules::SiteModifier;
use crate::state::GameState;
use crate::summon::Marks;

/// Marks that have to wait for their place in the order.
pub(crate) fn all(orders: &Orders) -> impl Iterator<Item = Marks> {
    orders.iter().flat_map(|order| order.remaining()).filter_map(|trigger| match trigger {
        Trigger::Marks(marks) => Some(*marks),
        _ => None,
    })
}

/// Whether the other player's triggers come before a mark, or its controller may put one of
/// their own there.
pub(super) fn wait(orders: &Orders, state: &GameState) -> bool {
    let [first, second] = crate::turn::order::storyline_order(state.active_player)
        .map(|player| orders[usize::from(player)].remaining());
    second.iter().any(Trigger::is_marks) && !first.iter().all(Trigger::is_marks)
        || [first, second].into_iter().any(|own| {
            own.iter().any(Trigger::is_marks) && own.iter().any(|trigger| trigger.meets_marks(state))
        })
}

impl Trigger {
    pub(super) fn is_marks(&self) -> bool {
        matches!(self, Self::Marks(_))
    }

    /// Whether this can do something else to a minion that has gained its marks than to one that
    /// hasn't. A Ward stops damage, destruction and an opponent's targeting. Stealth stops the
    /// targeting and ends with an interaction. A Lance adds to a strike and can be dropped.
    /// Silence and disability stop all three. Anything not known to do none of this may matter.
    pub(super) fn meets_marks(&self, state: &GameState) -> bool {
        match self {
            Self::Marks(_) => false,
            // Archangel Raphael has a Ward, and no Avatar hits back when he strikes it. A strike
            // would end the Stealth of a minion that borrows his Genesis.
            Self::Genesis { card, .. } => !spares_marks(*card)
                && card.minion_trigger_rule() != Some(MinionTriggerRule::GenesisStrikeOrWardNearbyAvatar),
            Self::GrantedGenesis { card, deathrite: false, .. } => !spares_marks(*card),
            Self::Aura(event) => !event.only_charges(),
            // Dark Alley gives Stealth, whatever the minion has already. An aura there can do more.
            Self::Site { unit_id, source, region, granted: None, .. } => {
                let (Some(site), Some(unit)) = (source.find(state), state.live_unit(*unit_id)) else { return true };
                site.card.site_modifier() != Some(SiteModifier::FirstEntryStealth)
                    || super::watcher(state, site, &unit, Loc { sq: site.sq, region: *region }).is_some()
            }
            _ => true,
        }
    }
}

/// A Genesis that only moves cards between piles and hands, changes life totals or mana, or does
/// something to others that they can't answer.
fn spares_marks(card: CardId) -> bool {
    use crate::catalog::minion_entry::MinionEntryRule;
    use crate::effects::EffectOp;
    use crate::generated_rule_permissions::{EncounterRule, EntryCommand, resolution::{BanishPlan, PileAccess, Program}};
    use crate::summon::unit_genesis::UnitGenesis;

    let effects = crate::generated_effects::CARD_IR[usize::from(card.0)].genesis;
    !effects.is_empty() && effects.iter().all(|effect| matches!(effect,
        EffectOp::DrawSpellbook { .. } | EffectOp::DrawAtlas { .. } | EffectOp::DrawCounted(_)
        | EffectOp::MillSpellbook { .. } | EffectOp::DiscardRandom { .. }
        | EffectOp::GainMana { .. } | EffectOp::GainLife { .. } | EffectOp::LoseLife { .. }))
        || matches!(card.unit_genesis(), Some(UnitGenesis::LoseLifePerEvilMinion { .. }
            | UnitGenesis::MillSpellbook { .. } | UnitGenesis::DrawBottomSpellbook))
        || matches!(card.minion_trigger_rule(), Some(MinionTriggerRule::GenesisPrivateSpell))
        || matches!(card.minion_entry_rule(), Some(MinionEntryRule::GenesisTapNearbyEnemyDropAll))
        || matches!(card.entry_hand_or_control(), Some(EntryCommand::PrivateHand { .. }))
        || matches!(card.genesis_program(), Some(Program::Banish(BanishPlan { access: PileAccess::SearchSpellbook, .. })))
        || matches!(card.encounter_rule(), Some(EncounterRule::BeastCompanion { .. }))
}
