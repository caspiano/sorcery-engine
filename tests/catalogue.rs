#![cfg(feature = "catalogue")]

use sorcery_engine::{
    cards::{CardId, catalogue},
    deck::{CopyRule, DeckViolation, DeckZone, validate_entries},
    state::GameFormat,
};

#[test]
fn every_public_key_round_trips() {
    let index = catalogue();
    for card in index.cards() {
        assert_eq!(index.resolve(card.name), Some(card.id));
        for key in card.codex_id.into_iter().chain(card.publisher_slug) {
            assert_eq!(index.resolve(key), Some(card.id));
        }
        for printing in &card.printings {
            assert_eq!(Some(printing.codex_id), card.codex_id);
            for key in [printing.printing_id, printing.slug] {
                assert_eq!(index.resolve(key), Some(card.id));
                assert_eq!(
                    index.printing(key).unwrap().printing_id,
                    printing.printing_id
                );
            }
        }
    }
    assert!(index.card(CardId(u16::MAX)).is_none());
    for key in ["", "-", "P999999", "C999999"] {
        assert!(index.deck_entry(key, DeckZone::Atlas, 1).is_none());
    }
}

#[test]
fn editions_share_a_copy_limit() {
    let index = catalogue();
    let entries = [
        index.deck_entry("Sorcerer", DeckZone::Avatar, 1).unwrap(),
        index.deck_entry("P001055", DeckZone::Spellbook, 3).unwrap(),
        index.deck_entry("P001057", DeckZone::Spellbook, 2).unwrap(),
    ];
    let id = index.resolve("C000260").unwrap();
    assert_eq!(index.resolve(" rIPtide "), Some(id));
    let errors = validate_entries(GameFormat::Constructed, &entries).unwrap_err();
    assert!(errors.contains(&DeckViolation::Copies(id, CopyRule::Rarity, 5, 4)));
}

#[test]
fn search_and_export_preserve_faces_and_unknown_history() {
    let index = catalogue();
    let druid = index
        .search("NEARBY ALLIED SITES")
        .find(|c| c.name == "Druid")
        .unwrap();
    assert_eq!(druid.codex_id, Some("C000459"));
    assert!(druid.printings.iter().any(|p| p.has_back));
    assert_eq!(index.printing("P001611").unwrap().printed_as_current, None);
    let json = serde_json::to_value(druid).unwrap();
    assert!(json.get("id").is_none());
    assert!(
        json["back_text"]
            .as_str()
            .unwrap()
            .contains("Nearby allied sites")
    );
}

#[test]
fn decisions_link_back_to_card_examples() {
    let index = catalogue();
    let card = index.card(index.resolve("Gilman House").unwrap()).unwrap();
    assert!(card.ruling_ids.contains(&"transform_control"));
    for card in index.cards() {
        for key in &card.ruling_ids {
            assert!(
                index.rulings()[key]
                    .examples
                    .iter()
                    .any(|e| e.card == card.name)
            );
        }
    }
}
