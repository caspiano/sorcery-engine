//! Official FAQs for Pass-plug Serpent.
use crate::support::*;

/// FAQ, Pass-plug Serpent: can it intercept the enemy that it came up to meet? "Yes, assuming the Serpent is untapped of
/// course. Merely moving through the Pass-plug Serpent won't allow interception."
#[test]
fn it_can_intercept_an_enemy_that_stops_where_it_comes_up() {
    // The enemy enters from 9. Square 8 is near the Serpent and square 7 is one step further.
    for (tapped, dest) in [(false, 8), (true, 8), (false, 7)] {
        let mut state = realm();
        site(&mut state, 7, 1, "Valley");
        site(&mut state, 13, 0, "Valley");
        let serpent = put(&mut state, "Pass-plug Serpent", 0, at(13, Underground));
        unit_mut(&mut state, serpent).tapped = tapped;
        let steed = put(&mut state, "Phantom Steed", 1, at(9, Surface));
        state.active_player = 1;
        walk(&mut state, 1, steed, at(dest, Surface));
        act(&mut state, 0, Action::ChooseEntity { entity_id: Some(serpent) });
        assert_eq!((unit(&state, serpent).sq, unit(&state, serpent).region), (8, Surface));
        let stay = Action::ChooseMoveAttack { attacker_id: steed, target: None };
        if offers(&state, 1).contains(&stay) { act(&mut state, 1, stay); }
        assert_eq!(unit(&state, steed).sq, dest);
        let intercept = Action::Intercept { unit_id: Some(serpent) };
        assert_eq!(offers(&state, 0).contains(&intercept), !tapped && dest == 8, "tapped {tapped}, to {dest}");
        if !tapped && dest == 8 {
            act(&mut state, 0, intercept);
            assert!(unit(&state, serpent).tapped && !alive(&state, steed));
            assert_eq!(unit(&state, serpent).damage, 2);
        }
    }
}
