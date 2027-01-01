//! Official FAQs for Grapple Shot.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// FAQ, Grapple Shot and Mariner's Curse: "once the unit being dragged reaches site B, it will be submerged, and
/// live." Its next step on the surface fails, and "there's no strike from Grapple Shot".
#[test]
fn a_minion_that_is_submerged_on_the_way_stops_there_and_does_not_strike() {
    for curse in [true, false] {
        let mut state = realm();
        for sq in 5..=7 {
            site(&mut state, sq, 0, "Pond");
        }
        if curse {
            // Squares 0, 1, 5 and 6.
            cast_aura(&mut state, "Mariner's Curse", 0);
        }
        let kelpie = put(&mut state, "Coral-Reef Kelpie", 0, at(5, Surface));
        let enemy = put(&mut state, "Brown Bears", 1, at(7, Surface));
        cast_magic(&mut state, "Grapple Shot", None, None);
        act(&mut state, 0, Action::ChooseUnit { unit_id: kelpie });
        act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::East });
        let place = (unit(&state, kelpie).sq, unit(&state, kelpie).region);
        let strike = Action::ChooseTarget { target_id: Some(enemy) };
        if curse {
            assert_eq!(place, (6, Underwater));
            assert!(!state.has_pending_response(), "no strike");
            assert_eq!(state.players[0].hand, [card("Mariner's Curse")]);
        } else {
            assert_eq!(place, (7, Surface));
            act(&mut state, 0, strike);
        }
        assert_eq!(unit(&state, enemy).damage, if curse { 0 } else { 3 });
    }
}
