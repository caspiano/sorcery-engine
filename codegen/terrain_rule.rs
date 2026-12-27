use crate::Card;
#[path = "terrain_rule_ops.rs"]
mod ops;
pub(crate) use ops::TerrainRule;
use ops::TerrainRule::*;

#[path = "dsl/families/terrain_rule.rs"]
mod terrain_rule_rules;
use terrain_rule_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, TerrainRule)> {
    super::bind_policy!(c, RULES, TerrainRule)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    out.push_str(include_str!("terrain_rule_ops.rs"));
    super::emit_bound_policy(out, cards, "terrain_rule", "TerrainRule", slots.iter().map(|s| s.terrain.map(|(_, op)| op)));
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
