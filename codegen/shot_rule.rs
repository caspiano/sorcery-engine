use super::{Bound, Slots};
use crate::Card;
#[path = "shot_rule_ops.rs"]
pub(super) mod ops;
use ops::{ShotRule, ShotRule::*};

#[path = "dsl/families/shot_rule.rs"]
mod shot_rule_rules;
use shot_rule_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, ShotRule)> {
    super::bind_policy!(c, RULES, ShotRule)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str(include_str!("shot_rule_ops.rs"));
    super::emit_bound_policy(out, cards, "shot_rule", "ShotRule", slots.iter().map(Slots::shot_rule));
    out.push('\n');
}

#[test]
fn printed_rules_survive_a_rename_and_reject_the_wrong_kind() {
    super::assert_printed_bindings(RULES, bind);
}

impl Slots {
    pub(crate) fn shot_rule(&self) -> Option<ShotRule> {
        self.find_source(|rule| match rule {
            Bound::ShotRule(shot) => Some(*shot),
            _ => None,
        })
    }
}

impl ShotRule {
    pub(crate) fn cemetery(self) -> bool {
        matches!(self, Volley { banish_recast: true, .. })
    }

    pub(crate) fn declares_x(self) -> bool {
        matches!(self, Volley { count: None, .. })
    }
}
