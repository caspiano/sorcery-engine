use super::Card;
use crate::catalog::core_plans::summon_at_avatar;
use crate::declarations::{END_TURN_POLICY_RULES, EndTurnPolicySpec};
use std::fmt::Write;

fn delayed_destruction(c: &Card) -> bool {
    END_TURN_POLICY_RULES.iter().any(|(kind, text, rule)| {
        c.kind == *kind
            && c.text == text.line
            && matches!(rule, EndTurnPolicySpec::DelayedDestroyTarget)
    })
}

pub(super) fn emit(cards: &[Card], out: &mut String) {
    out.push_str("\nimpl crate::unit_magic::Resolution {\n    pub(crate) fn declared_spell(card: CardId, x: u16) -> Self {\n        match card.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        use crate::catalog::core_plans::{Sequence, sequence};
        use crate::catalog::core_plans::{Spell::*, spell};
        if let Some(op) = sequence(c) {
            assert!(!summon_at_avatar(c) && !delayed_destruction(c) && spell(c).is_none());
            let route = match op {
                Sequence::RandomFreeCopyThenOffer { .. } => "Chaoswish",
                Sequence::RearrangeTwoByTwo { .. } => "Earthquake",
                Sequence::SacrificeCasterOrLoseHalf { .. }
                | Sequence::FloodRealmAndSubmerge { .. } => continue,
            };
            writeln!(out, "            {id} => Self::{route}, // {}", c.name).unwrap();
        } else if let Some(plan) = spell(c) {
            let route = match plan {
                DestroyOwnedOrControlledThenExplode { .. } => "Detonate",
                RedirectNearbyAlliesUntilNextTurn { .. } => "EnduringFaith",
                EnemySurfaceMinions { .. } => "MurderOfCrows",
                AllyPowerThisTurn { .. } => "Overpower",
                StepAlliedMinion { .. } => "SecondWind",
                StrikeAdjacentEnemy { .. } => "Smite",
                DamageNearbyMinion { .. } | StealthAlliedMinions { .. } => continue,
            };
            assert!(!summon_at_avatar(c) && !delayed_destruction(c));
            writeln!(out, "            {id} => Self::{route}, // {}", c.name).unwrap();
        } else if crate::catalog::core_plans::conjure_copy(c) {
            writeln!(out, "            {id} => Self::Replication, // {}", c.name).unwrap();
        }
    }
    // Preserve the protocol order of the two continuation variants.
    for (variant, matches) in [
        ("ReleaseHounds", summon_at_avatar as fn(&Card) -> bool),
        ("WarpSpasm", delayed_destruction),
    ] {
        let mut found = false;
        for (id, c) in cards.iter().enumerate().filter(|(_, c)| matches(c)) {
            assert_eq!(c.kind, "Magic");
            found = true;
            writeln!(out, "            {id} => Self::{variant}, // {}", c.name).unwrap();
        }
        assert!(found, "review spell resolution for {variant}");
    }
    out.push_str("            _ => Self::Spell { x },\n        }\n    }\n}\n");
}

#[test]
fn reordered_routes_keep_their_ids_and_reject_changed_instructions() {
    let mut cards: Vec<Card> =
        serde_json::from_str(include_str!("../../cards/catalogue.json")).unwrap();
    cards.retain(|c| delayed_destruction(c) || summon_at_avatar(c));
    assert_eq!(cards.len(), 2);
    cards.reverse();
    for (id, card) in cards.iter_mut().enumerate() {
        card.name = format!("Renamed {id}");
    }
    let mut out = String::new();
    emit(&cards, &mut out);
    for (id, c) in cards.iter().enumerate() {
        let variant = if summon_at_avatar(c) {
            "ReleaseHounds"
        } else {
            "WarpSpasm"
        };
        assert!(out.contains(&format!(" {id} => Self::{variant}, // {}", c.name)));
    }
    cards[0].text.push_str(" Draw a card.");
    assert!(std::panic::catch_unwind(|| emit(&cards, &mut String::new())).is_err());
}
