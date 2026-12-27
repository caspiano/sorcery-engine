use super::{Bound, Slots};
use crate::Card;
use crate::dsl::selection::Selection::{Choose, Target};
pub(super) mod ops {
    use crate::dsl::selection::Selection;
    include!("prompted_genesis_ops.rs");
}
use ops::{Outcome::*, PromptedGenesis, PromptedGenesis::*, Reach::*, Subject::*};

#[path = "dsl/families/prompted_genesis.rs"]
mod prompted_genesis_rules;
use prompted_genesis_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, PromptedGenesis)> {
    super::bind_policy!(c, RULES, PromptedGenesis)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str("pub(crate) mod entry_choice { use super::selection::Selection::{self,*}; use self::{Reach::*,Subject::*,Outcome::*};\n");
    out.push_str(include_str!("prompted_genesis_ops.rs"));
    let rules = slots.iter().map(|slot| slot.sources.iter().find_map(|(_, source)| match source {
        Bound::PromptedGenesis(rule) => Some(*rule),
        _ => None,
    }));
    super::emit_bound_policy(out, cards, "prompted_genesis", "PromptedGenesis", rules);
    out.push_str(" }\n");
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
