use crate::Card;
#[allow(dead_code)]
pub(super) mod ops {
    include!("shot_arrival.rs");
    include!("shot_trigger_ops.rs");
}
use ops::OnArrival::*;
use ops::{ShotTrigger, ShotTrigger::*};

#[path = "dsl/families/shot_trigger.rs"]
mod shot_trigger_rules;
use shot_trigger_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, ShotTrigger)> {
    super::bind_policy(c, RULES)
}

pub(super) fn emit(out: &mut String, cards: &[Card]) {
    out.push_str("#[cfg_attr(feature = \"ecs-replay\", derive(serde::Serialize))]\n");
    out.push_str(include_str!("shot_arrival.rs"));
    out.push_str("use self::OnArrival::*;\n");
    out.push_str(include_str!("shot_trigger_ops.rs"));
    super::emit_policy(out, cards, "shot_trigger", "ShotTrigger", bind);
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
