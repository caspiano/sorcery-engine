use crate::Card;
pub(super) mod ops {
    use crate::catalog::OutputCard;
    include!("minion_rule_ops.rs");
}
use ops::{MinionRule, MinionRule::*};

#[path = "dsl/families/minion_rule.rs"]
mod minion_rule_rules;
use minion_rule_rules::RULES;

fn leave_token(line: &str) -> Option<MinionRule> {
    use super::OutputCard;
    let body = line.strip_prefix("Whenever this Army ")
        .or_else(|| line.strip_prefix("Whenever this minion "))?;
    let (event, target) = body.strip_suffix(" token behind.")?.split_once(", it leaves a ")?;
    let (on_move, on_damage) = match event {
        "moves or takes damage" => (true, true),
        "moves" => (true, false),
        "takes damage" => (false, true),
        _ => return None,
    };
    let token = [OutputCard::Skeleton, OutputCard::FootSoldier]
        .into_iter().find(|card| card.name() == target)?;
    Some(LeaveToken { token, on_damage, on_move })
}

pub(crate) fn bind(c: &Card) -> Option<(&str, MinionRule)> {
    let fixed = super::bind_policy!(c, RULES, MinionRule);
    if c.kind != "Minion" {
        return fixed;
    }
    let mut triggers = c.text.lines().map(str::trim)
        .filter_map(|line| leave_token(line).map(|rule| (line, rule)));
    let Some(trigger) = triggers.next() else { return fixed };
    // This column can store a single rule. Check single-line siblings too,
    // since bind_policy normally treats blank lines as paragraph boundaries.
    let collides = fixed.is_some() || triggers.next().is_some() || c.text.lines().any(|line| {
        RULES.iter().any(|&(kind, text, _)| kind == c.kind && text == line.trim())
    });
    assert!(!collides, "ambiguous minion rule on {}: {}", c.name, trigger.0);
    Some(trigger)
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    out.push_str(include_str!("minion_rule_ops.rs"));
    super::emit_bound_policy(out, cards, "minion_rule", "MinionRule", slots.iter().map(|s| s.minion_rule.as_ref().map(|(_, op)| *op)));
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

#[test]
fn conflicting_minion_rules_never_shadow_a_token_trigger() {
    let trigger = "Whenever this minion moves, it leaves a Skeleton token behind.";
    for sibling in [trigger, "Untaps the first time they take damage each turn."] {
        for text in [format!("{sibling}\n{trigger}"), format!("{trigger}\n\n{sibling}")] {
            let card: Card = serde_json::from_value(serde_json::json!({
                "name":"Fixture", "type":"Minion", "text":text, "keywords":{}, "script":{}
            })).unwrap();
            assert!(std::panic::catch_unwind(|| bind(&card)).is_err());
        }
    }
    assert!(leave_token("Whenever this minion moves, it leaves a Shoggoth token behind.").is_none());
}
