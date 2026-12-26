//! Audit the shipped inputs, independently of compiler dispatch. The checked
//! report is only used to select the cases and compare their expected results.
use super::program_projection;
use crate::effects;
use std::collections::{BTreeSet, HashMap};

pub(crate) fn verify_direct_operations(pilot: &str) {
    let mut cards = crate::catalogue();
    crate::declarations::apply_printing_corrections(&mut cards);
    let rows: Vec<_> = pilot
        .lines()
        .skip(1)
        .map(|row| row.split('\t').collect::<Vec<_>>())
        .collect();
    let mut covered = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for row in &rows {
        assert!(
            matches!(row[15], "typed" | "no clause" | "inert"),
            "{} {}",
            row[0],
            row[4]
        );
        assert!(
            keys.insert((row[0], row[4])),
            "duplicate occurrence on {}",
            row[0]
        );
        covered.insert(row[0]);
    }
    assert_eq!(covered.len(), cards.len());
    let direct: Vec<_> = rows.iter().filter(|r| r[7] == "CARD_IR").collect();
    assert!(!direct.is_empty());
    for card in &mut cards {
        assert!(
            covered.contains(card.name.as_str()),
            "missing {}",
            card.name
        );
        if direct.iter().any(|row| row[0] == card.name) {
            // The direct projection must not rely on a secondary hook summary.
            card.properties = &[];
            card.compact = Default::default();
        }
    }
    cards.reverse();
    let ids: HashMap<_, _> = cards
        .iter()
        .enumerate()
        .map(|(id, c)| (c.name.as_str(), id))
        .collect();
    let slots = super::bind_cards(&cards);
    let (_, _, evidence) = effects::emit_with_evidence(&cards, &ids, &slots);
    for row in direct {
        let (hook, ordinal) = row[4].split_once('/').unwrap();
        let actual = program_projection(&evidence[ids[row[0]]], hook, ordinal);
        assert_eq!(
            actual,
            Some((row[6].to_owned(), "CARD_IR")),
            "{} {}",
            row[0],
            row[4]
        );
    }
}

#[test]
fn direct_declarations_are_reachable_without_duplicate_phase_owners() {
    use crate::dsl::programs::{HOOKS, MANA};
    let mut cards = crate::catalogue();
    crate::declarations::apply_printing_corrections(&mut cards);
    for &(kind, text, phase, _) in HOOKS {
        assert!(
            cards
                .iter()
                .any(|c| c.kind == kind && c.text.lines().any(|line| line == text)),
            "missing {kind} {phase:?} body: {text}"
        );
        assert_eq!(
            HOOKS
                .iter()
                .filter(|r| (r.0, r.1, r.2) == (kind, text, phase))
                .count(),
            1
        );
    }
    for &(kind, text, _) in MANA {
        assert!(
            cards.iter().any(|c| c.kind == kind && c.text == text),
            "missing income: {text}"
        );
    }
}

#[test]
fn catalogue_uses_dsl_properties_without_imported_scripts() {
    let mut cards: Vec<crate::Card> =
        serde_json::from_str(include_str!("../../cards/catalogue.json")).unwrap();
    assert!(cards.iter().all(|card| card.script.is_null()));
    cards.reverse();
    crate::dsl::traits::bind(&mut cards, true);
    for card in &cards {
        assert!(card.script.is_null(), "canonical binding wrote JSON");
        for field in ["onCast", "genesis", "startOfTurn", "endOfTurn", "deathrite"] {
            assert!(
                card.script.get(field).is_none(),
                "unexpected {field} on {}",
                card.name
            );
        }
    }
}

#[test]
#[should_panic(expected = "missing DSL printing")]
fn unregistered_printing_is_rejected() {
    let mut cards = crate::catalogue();
    cards[0].name = "Unregistered synthetic printing".into();
    crate::dsl::traits::bind(&mut cards, true);
}
