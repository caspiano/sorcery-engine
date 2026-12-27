//! Sensitivity check for source names. This probes the compiler after
//! catalogue properties and printing corrections have been attached.
use super::*;
use std::collections::BTreeMap;

fn hook_data(h: Hook) -> (Vec<Operand>, bool) {
    (h.ops, h.incomplete)
}

#[test]
fn audit_printing_names() {
    let mut cards = crate::catalogue();
    crate::declarations::apply_printing_corrections(&mut cards);
    let mut changes = BTreeMap::<&str, Vec<String>>::new();
    for card in &mut cards {
        let original = card.name.clone();
        let slots = crate::catalog::instructions(card);
        let domain = target(card);
        let cast = reviewed_cast(card);
        let entry = hook_data(genesis(card));
        let death = hook_data(hook_or_extract(card, DrawHook::Deathrite));
        let end = hook_data(end_turn(card));
        // Preserve printed self-reference prefixes such as "Sacrifice Mix".
        card.name.push_str(" (renamed)");
        let renamed = crate::catalog::instructions(card);
        let mut check = |stage, changed, expected| {
            assert_eq!(
                changed, expected,
                "review {stage} name dependency on {original}"
            );
            if changed {
                changes.entry(stage).or_default().push(original.clone());
            }
        };
        // This comparison is a change detector only. The full engine and
        // semantic checks compare the emitted results independently.
        check(
            "bound rules",
            format!("{slots:?}") != format!("{renamed:?}"),
            RULE_PERMISSIONS
                .iter()
                .any(|(_, name, ..)| *name == original)
                || AVATAR_RULES.iter().any(|(name, ..)| *name == original),
        );
        check(
            "cast target",
            domain != target(card),
            false,
        );
        check("cast", cast != reviewed_cast(card), false);
        check("Genesis", entry != hook_data(genesis(card)), false);
        check(
            "Deathrite",
            death != hook_data(hook_or_extract(card, DrawHook::Deathrite)),
            false,
        );
        check(
            "end of turn",
            end != hook_data(end_turn(card)),
            card.text
                .lines()
                .any(|line| line == format!("At the end of your turn, untap {original}.")),
        );
        card.name = original;
    }
    println!("Probed {} printings", cards.len());
    for (stage, names) in changes {
        println!("{stage} ({})  {}", names.len(), names.join(", "));
    }
}

#[test]
fn cast_targets_follow_the_action_and_respect_imported_inputs() {
    use crate::dsl::book;
    let mut source = crate::catalogue()
        .into_iter()
        .find(|c| c.name == book::Gigantism::NAME)
        .unwrap();
    for (line, expected) in [
        (book::Gigantism::TEXT, Target::AllyUnit),
        (book::GiftOfTheWolf::TEXT, Target::AllyMinion),
        (book::Riptide::TEXT, Target::WaterSite),
        (book::HarvestFestival::TEXT, Target::AlliedSite),
        (book::AshOfEffort::TEXT, Target::AlliedSite),
        (book::DreamQuest::TEXT, Target::None),
        (book::MeteorShower::TEXT, Target::None),
        (book::Telekinesis::TEXT, Target::Telekinesis),
    ] {
        source.text = line.into();
        assert_eq!(target(&source), expected, "{line}");
    }
    source.script = serde_json::json!({"targets": [{"what": "enemyUnit"}]});
    assert_eq!(target(&source), Target::EnemyUnit);
    source.script = Value::Null;
    assert_eq!(target(&source), Target::Telekinesis);
}
