use crate::Card;
#[path = "permanent_rule_ops.rs"]
pub(crate) mod ops;
use ops::{PermanentRule, PermanentRule::*};

#[path = "dsl/families/permanent_rule.rs"]
mod permanent_rule_rules;
use permanent_rule_rules::RULES;

super::slot_policy!(PermanentRule, permanent_rule, permanent);

pub(crate) fn on_entry(slot: &super::Slots) -> bool {
    matches!(
        slot.permanent,
        Some((
            _,
            HideSoul { .. }
                | TreasureOnResummon { .. }
                | ConjureBrokenArms
                | OpponentStepsLeavingTreasure { .. }
                | ConjureTreasureOnEnemySite
        ))
    )
}
