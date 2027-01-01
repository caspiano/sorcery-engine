//! Official FAQs for Scourge Zombies.
use crate::support::*;

/// FAQ, Scourge Zombies, on dying together with an allied Mortal: "No, since the Scourge Zombies must be in the cemetery for
/// their ability to trigger when the mortal dies."
#[test]
fn they_do_not_return_for_a_mortal_that_dies_with_them() {
    for already_dead in [false, true] {
        let mut state = realm();
        let mortal = put(&mut state, "Foot Soldier", 0, at(12, Surface));
        if already_dead {
            state.players[0].cemetery.push(card("Scourge Zombies"));
        } else {
            put(&mut state, "Scourge Zombies", 0, at(12, Surface));
        }
        cast_magic(&mut state, "Minor Explosion", Some(12), None);
        assert!(!alive(&state, mortal));
        assert!(state.players[0].cemetery.contains(&card("Scourge Zombies")));
        let rise = Action::ChooseEntity { entity_id: Some(mortal) };
        assert_eq!(offers(&state, 0).contains(&rise), already_dead);
        assert_eq!(state.has_pending_response(), already_dead);
        if already_dead {
            act(&mut state, 0, rise);
            let zombies = unit(&state, named(&state, "Scourge Zombies"));
            assert_eq!((zombies.sq, zombies.tapped), (12, true));
        }
    }
}
