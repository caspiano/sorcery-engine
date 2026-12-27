use crate::Card;
#[path = "encounter_rule_ops.rs"]
pub(super) mod ops;
use ops::{EncounterRule, EncounterRule::*};

#[path = "dsl/families/encounter_rule.rs"]
mod encounter_rule_rules;
use encounter_rule_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, EncounterRule)> {
    super::bind_policy!(c, RULES, EncounterRule)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    out.push_str(include_str!("encounter_rule_ops.rs"));
    super::emit_bound_policy(out, cards, "encounter_rule", "EncounterRule", slots.iter().map(|s| s.encounter.map(|(_, op)| op)));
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
        slot.encounter,
        Some((
            _,
            PullAdjacentKiller
                | ShootOrGainSpellcaster { .. }
                | ConjureBrokenArtifact
                | QuestSite { .. }
                | BeastCompanion { .. }
                | RaiseMortalOrArtifactThenShuffleSelf
                | Frozen { .. }
                | RaiseNearbyVoidwalkers
        ))
    )
}
