use crate::Card;
#[path = "permanent_rule_ops.rs"]
pub(crate) mod ops;
use ops::{PermanentRule, PermanentRule::*};

#[path = "dsl/families/permanent_rule.rs"]
mod permanent_rule_rules;
use permanent_rule_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, PermanentRule)> {
    super::bind_policy!(c, RULES, PermanentRule)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    out.push_str(include_str!("permanent_rule_ops.rs"));
    super::emit_bound_policy(out, cards, "permanent_rule", "PermanentRule", slots.iter().map(|s| s.permanent.map(|(_, op)| op)));
    out.push('\n');
}

#[test]
fn printed_rules_survive_a_rename_and_reject_the_wrong_kind() {
    for &(kind, text, op) in RULES {
        let mut c: Card = serde_json::from_value(
            serde_json::json!({"name":"Renamed","type":kind,"text":text,"keywords":{},"script":{}}),
        )
        .unwrap();
        assert_eq!(bind(&c), Some((text, op)));
        c.kind.clear();
        assert!(bind(&c).is_none());
    }
}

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
