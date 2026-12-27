use crate::Card;
#[path = "encounter_rule_ops.rs"]
pub(super) mod ops;
use ops::{EncounterRule, EncounterRule::*};

#[path = "dsl/families/encounter_rule.rs"]
mod encounter_rule_rules;
use encounter_rule_rules::RULES;

super::slot_policy!(EncounterRule, encounter_rule, encounter);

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
