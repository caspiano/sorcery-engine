use crate::Card;
use std::fmt::Write;
#[path = "equipment_rule_ops.rs"]
mod ops;
pub(crate) use ops::{EquipmentRule, Weapon, WeaponCost, WeaponTarget};
use ops::EquipmentRule::*;

#[path = "dsl/families/equipment_rule.rs"]
mod equipment_rule_rules;
use equipment_rule_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, EquipmentRule)> {
    super::bind_policy!(c, RULES, EquipmentRule)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    // Named exception and titles are printed selection criteria.
    out.push_str(
        "impl crate::cards::CardId { pub(crate) fn court_guest(self)->bool { match self.0 {\n",
    );
    for (id, c) in cards.iter().enumerate() {
        if c.kind == "Minion"
            && (super::super::declarations::COURT_GUESTS.contains(&c.name.as_str())
                || c.name
                    .split_whitespace()
                    .any(|word| matches!(word, "Knight" | "Knights" | "Sir" | "Dame")))
        {
            writeln!(out, "{id} => true, // {}", c.name).unwrap();
        }
    }
    out.push_str("_=>false,} } }\n");
    out.push_str(include_str!("equipment_rule_ops.rs"));
    super::emit_bound_policy(out, cards, "equipment_rule", "EquipmentRule", slots.iter().map(|s| s.equipment.map(|(_, op)| op)));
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
