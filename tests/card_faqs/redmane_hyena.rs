//! Official FAQs for Redmane Hyena.
use crate::support::*;

/// FAQ, Redmane Hyena, on whether it stops being a Beast: "No, it will be both a Demon and a Beast."
#[test]
fn it_is_a_beast_and_a_demon_after_banishing_a_demon() {
    for (dead, demon) in [("Vile Imp", true), ("Bosk Troll", false)] {
        let mut state = realm();
        state.players[0].cemetery.push(card(dead));
        let hyena = cast_minion(&mut state, "Redmane Hyena", at(7, Surface));
        act(&mut state, 0, Action::ChooseCemeteryCard { card: Some(CemeteryCard { owner: 0, index: 0 }) });
        assert_eq!(state.players[0].banished.as_slice(), [card(dead)]);

        // "May be cast by an allied Beast or Dragon."
        hold(&mut state, 0, "Firebreathing");
        let breathe = Action::CastMagic { hand_idx: 0, caster_id: hyena, target_sq: None, target_unit: None };
        assert!(offers(&state, 0).contains(&breathe), "{dead}: still a Beast");
        // "Banish all Demon and Undead minions at target location"
        cast_magic(&mut state, "Exorcism", Some(7), None);
        assert_eq!(alive(&state, hyena), !demon, "{dead}");
    }
}
