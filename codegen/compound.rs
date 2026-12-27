//! Splice supported clauses without adding any card, tag or runtime route.
use super::*;
use crate::domain::{Branch, Change, Event, Need, Op, Resource, Role, emit, write};
use crate::dsl::book;

#[test]
fn renamed_minions_share_printed_operands_between_runtime_and_analysis() {
    let mut cards = crate::catalogue();
    let first = cards.len();
    let variants = [
        (book::BaneWidow::TEXT, "Target(Minion)", true),
        (book::DemonHunter::TEXT, "Target(Demon)", false),
        (book::HelpfulHob::TEXT, "Choose(TappedAlly)", false),
        (book::MesmerDemon::TEXT, "Target(EnemyMinion)", false),
    ];
    for (i, (trigger, _, _)) in variants.iter().enumerate() {
        let (grant, aim) = if i % 2 == 0 {
            (
                "Other nearby allies have +3 power.",
                "Tap → Shoot a projectile that deals 7 damage.",
            )
        } else {
            (
                "Other nearby minions have -4 power.",
                "Once per game → Throw a projectile that deals 5 damage.",
            )
        };
        let mut card: Card = serde_json::from_value(serde_json::json!({
            "type": "Minion", "name": format!("Spliced {i}"), "keywords": {"airborne": true},
            "cost": i+1,
        }))
        .unwrap();
        card.text = format!("Airborne\n\n{grant}\n\n{trigger}\n\n{aim}");
        cards.push(card);
    }
    let slots = bind_cards(&cards);
    let mut resolutions = String::new();
    emit_resolutions(&mut resolutions, &cards, &slots);
    for (i, (_, selection, optional)) in variants.into_iter().enumerate() {
        let card = &cards[first + i];
        let cards = std::slice::from_ref(card);
        let slots = std::slice::from_ref(&slots[first + i]);
        let mut output = definitions(cards);
        ongoing_grants(&mut output, cards, slots);
        prompted_genesis::emit(&mut output, cards, slots);
        aim::emit(&mut output, cards, slots);
        let (cost, payment, damage, power, recipient) = if i % 2 == 0 {
            ("Tap", Resource::Tapped, 7, 3, ".allies()")
        } else {
            ("OncePerGame", Resource::Activation, 5, -4, ".minions()")
        };
        assert!(output.contains(&format!("cost: Some({})", i + 1)));
        assert!(output.contains(&format!("keywords: Keywords({})", Keywords::AIRBORNE)));
        assert!(output.contains(&format!("nearby().other(){recipient}.gain_power({power})")));
        assert!(output.contains(&format!(
            "cost: AimCost::{cost}, effect: AimEffect::Projectile({damage})"
        )));
        if i < 2 {
            assert!(output.contains(&format!("select: {selection}, optional: {optional}")));
        } else {
            assert!(
                resolutions
                    .lines()
                    .any(|line| line.ends_with(&card.name) && line.contains(selection))
            );
        }

        let ledger = card
            .text
            .split("\n\n")
            .zip(["Keyword", "Static", "Genesis", "Activated"])
            .map(|(clause, hook)| Clause {
                card: &card.name,
                hook,
                ordinal: "0",
                clause,
                route: "Native",
                ..Default::default()
            });
        let rows = project(cards, slots, ledger, &[], &[Default::default()]).rows;
        assert_eq!(rows.len(), 4);
        let terms = |key| &rows.iter().find(|row| row.key == key).unwrap().terms;
        assert!(
            terms("Keyword/0")
                .iter()
                .any(|t| t.printed_flag == Some(Keywords::AIRBORNE))
        );
        let ongoing = terms("Static/0");
        assert!(ongoing.iter().any(|t| {
            t.op == Op::Write(Resource::Power, Change::Add)
                && t.quantity
                    == write(Role::Ally, Resource::Power, Change::Add)
                        .n(power)
                        .quantity
        }));
        assert_eq!(
            ongoing
                .iter()
                .any(|t| t.conditions.iter().any(|c| c == "ally")),
            i % 2 == 0
        );
        let activation = terms("Activated/0");
        assert!(
            activation
                .iter()
                .any(|t| t.op == Op::Write(payment, Change::Set))
        );
        assert!(activation.iter().any(|t| t.op == Op::Emit(Event::Damage)
            && t.quantity == emit(Role::Selected, Event::Damage).n(damage).quantity));
        let entry = terms("Genesis/0");
        assert_eq!(
            entry
                .iter()
                .any(|t| t.op == Op::Read(Resource::Targetable, Need::Present)),
            selection.starts_with("Target(")
        );
        assert_eq!(
            entry
                .iter()
                .any(|t| t.op == Op::Choice && t.branch == Branch::Optional),
            optional
        );
        if i >= 2 {
            let side = if i == 2 { "ally" } else { "enemy" };
            assert!(
                entry
                    .iter()
                    .any(|t| t.op == Op::Read(Resource::Control, Need::Present)
                        && t.conditions.iter().any(|c| c == side))
            );
        }
    }
}
