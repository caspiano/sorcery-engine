use crate::Card;
#[path = "shot_rule_ops.rs"]
pub(super) mod ops;
use ops::{ShotRule, ShotRule::*};

#[path = "dsl/families/shot_rule.rs"]
mod shot_rule_rules;
use shot_rule_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, ShotRule)> {
    super::bind_policy(c, RULES)
}

pub(super) fn emit(out: &mut String, cards: &[Card]) {
    out.push_str(include_str!("shot_rule_ops.rs"));
    super::emit_policy(out, cards, "shot_rule", "ShotRule", bind);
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

pub(crate) fn cemetery(c: &Card) -> bool {
    matches!(bind(c), Some((_, Volley { banish_recast: true, .. })))
}

pub(crate) fn declares_x(c: &Card) -> bool {
    matches!(bind(c), Some((_, Volley { count: None, .. })))
}
