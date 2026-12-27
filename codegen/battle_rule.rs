use crate::Card;
#[path = "battle_rule_ops.rs"]
pub(crate) mod ops;
use ops::{BattleRule, BattleRule::*};

#[path = "dsl/families/battle_rule.rs"]
mod battle_rule_rules;
use battle_rule_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, BattleRule)> {
    super::bind_policy!(c, RULES, BattleRule)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    out.push_str(include_str!("battle_rule_ops.rs"));
    super::emit_bound_policy(out, cards, "battle_rule", "BattleRule", slots.iter().map(|s| s.battle_rule.as_ref().map(|(_, op)| *op)));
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
