//! Official FAQs for Highland Falconer.
use crate::support::*;
use sorcery_engine::engine::SearchPick;

/// FAQ, Highland Falconer: "If you searched your spellbook, shuffle it. If you end up summoning a beast from your hand,
/// you may still have searched your spellbook if you wanted."
#[test]
fn the_spellbook_is_shuffled_only_if_it_was_searched() {
    let book = [
        "Amazon Warriors", "Autumn Unicorn", "Bosk Troll", "Brown Bears", "Eltham Townsfolk", "Penitent Knight", "Wild Boars", "Hellhounds",
        "Vile Imp", "Cloud Spirit", "Sneak Thief", "Loot Goblin",
    ].map(card);
    for searched in [true, false] {
        let mut state = realm();
        state.players[0].spellbook = book.to_vec().into();
        state.players[0].hand = vec![card("Highland Falconer"), card("Ominous Owl")];
        act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 6, region: Surface });
        if searched {
            act(&mut state, 0, Action::SearchSpellbook);
        }
        act(&mut state, 0, Action::ChooseFoundCard { card: Some(SearchPick::Hand(0)) });
        assert_eq!(unit(&state, named(&state, "Ominous Owl")).sq, 6, "the Beast came from the hand");
        assert!(state.players[0].hand.is_empty() && !state.has_pending_response());
        let after = &state.players[0].spellbook;
        assert_eq!(after.as_slice() != book, searched);
        assert!(after.len() == book.len() && book.iter().all(|name| after.contains(name)));
    }
}
