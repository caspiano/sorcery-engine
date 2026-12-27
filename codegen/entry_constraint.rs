use crate::Card;
#[path = "entry_constraint_ops.rs"]
pub(super) mod ops;
use ops::{EntryConstraint, EntryConstraint::*};

#[path = "dsl/families/entry_constraint.rs"]
mod entry_constraint_rules;
use entry_constraint_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, EntryConstraint)> {
    super::bind_policy!(c, RULES, EntryConstraint)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    out.push_str(include_str!("entry_constraint_ops.rs"));
    super::emit_bound_policy(out, cards, "entry_constraint", "EntryConstraint", slots.iter().map(|s| s.entry_constraint.as_ref().map(|(_, op)| *op)));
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
