//! Official FAQs for Moonsong Talagelum.
use crate::support::*;
use sorcery_engine::deck::{CopyRule, DeckViolation};

/// FAQ, Moonsong Talagelum: can I include any number of it, as with Grey Wolves? "No." "You still must follow rarity restrictions."
#[test]
fn a_spellbook_may_hold_only_one() {
    let moonsong = card("Moonsong Talagelum");
    for (copies, expected) in [(1, Ok(())), (2, Err(vec![DeckViolation::Copies(moonsong, CopyRule::Rarity, 2, 1)]))] {
        // Magician needs no atlas. The rest of the spellbook shows that Grey Wolves have no limit.
        let mut deck = DeckSpec { avatar: card("Magician"), atlas: vec![], collection: vec![], spellbook: vec![card("Grey Wolves"); 60 - copies] };
        deck.spellbook.extend(vec![moonsong; copies]);
        assert_eq!(deck.validate(GameFormat::Constructed), expected);
    }
}
