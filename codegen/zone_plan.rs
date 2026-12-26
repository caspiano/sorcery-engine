use crate::Card;
pub(super) mod ops {
    use crate::catalog::OutputCard;
    include!("zone_plan_ops.rs");
}
use ops::{ZoneAction, ZoneAction::*, ZonePlan, ZonePlan::*};

impl ZoneAction {
    const fn then_draw(self) -> ZonePlan {
        ZonePlan::ThenDraw(self)
    }
}

#[path = "dsl/families/zone_plan.rs"]
mod zone_plan_rules;
use zone_plan_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(&'static str, ZonePlan)> {
    super::bind_policy(c, RULES)
}

pub(super) fn emit(out: &mut String, cards: &[Card]) {
    out.push_str(include_str!("zone_plan_ops.rs"));
    out.push_str("use self::ZoneAction::{PullIntoWater, RecycleUniques};\n");
    super::emit_policy(out, cards, "zone_plan", "ZonePlan", bind);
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

pub(crate) fn target(card: &Card) -> Option<crate::declarations::Target> {
    use crate::declarations::Target;
    if card.kind != "Magic" {
        return None;
    }
    Some(match bind(card)?.1 {
        BindUntilSpellcaster { on_entry: false } => Target::NearbyEvilMinion,
        DisableThenMayTransformAtStart { .. } => Target::NearbyMinion,
        ThenDraw(PullIntoWater) => Target::WaterSite,
        _ => Target::None,
    })
}
