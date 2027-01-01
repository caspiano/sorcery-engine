//! Official FAQs for Pathfinder.
use crate::support::*;

/// FAQ, Pathfinder and Ersatz Platz: "No, Pathfinder's ability specifies that the site must come from the top of your Atlas."
#[test]
fn he_cannot_play_a_collection_site_over_ersatz_platz() {
    for (name, allowed) in [("Sorcerer", true), ("Pathfinder", false)] {
        let mut state = realm_for(name, "Sorcerer");
        site(&mut state, 7, 0, "Ersatz Platz");
        void(&mut state, &[3]);
        state.players[0].collection = vec![card("Cornerstone")].into();
        state.players[0].atlas.push(card("Spire"));
        let offered = offers(&state, 0);
        assert_eq!(offered.contains(&Action::PlayCollectionSite { card: card("Cornerstone"), sq: 7 }), allowed, "{name}");
        assert_eq!(offered.contains(&Action::AvatarPlayAtlasSite { sq: 3 }), !allowed, "{name}");
        if !allowed {
            act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 3 });
            assert_eq!(state.sites[3].unwrap().card, card("Spire"));
            assert_eq!(state.sites[7].unwrap().card, card("Ersatz Platz"));
            assert_eq!(state.players[0].collection.as_slice(), [card("Cornerstone")]);
        }
    }
}

/// FAQ, Pathfinder and Pristine Paradise: "there is no opportunity for them to take advantage of the mana provided by
/// Pristine Paradise that turn, unless the Pathfinder has a way to move off the site."
#[test]
fn he_gets_no_mana_from_pristine_paradise_until_he_moves_off_it() {
    for (name, on_it, off_it) in [("Valley", 1, 1), ("Pristine Paradise", 0, 1)] {
        let mut state = realm_for("Pathfinder", "Sorcerer");
        void(&mut state, &[3]);
        state.players[0].atlas.push(card(name));
        let mana = state.available_mana(0);
        act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 3 });
        let pathfinder = avatar(&state, 0);
        assert_eq!(unit(&state, pathfinder).sq, 3);
        assert_eq!(state.available_mana(0), mana + on_it, "{name}");

        cast_magic(&mut state, "Blink", None, None);
        act(&mut state, 0, Action::Teleport { unit_id: pathfinder, dest: at(4, Surface) });
        assert_eq!(state.available_mana(0), mana + off_it - 2, "{name}, after paying 2 for Blink");
    }
}
