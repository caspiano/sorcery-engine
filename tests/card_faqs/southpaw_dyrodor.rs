//! Official FAQs for Southpaw Dyrodor.
use crate::support::*;

/// FAQ, Southpaw Dyrodor: "No, due to card text. Left to right is relative to the controlling player."
#[test]
fn the_swing_goes_from_its_controllers_left_to_right_and_cannot_be_mirrored() {
    // Squares on its left, above-left, above, above-right and right, as its controller sees them.
    for (player, sq, squares) in [(0, 7, [6, 11, 12, 13, 8]), (1, 12, [13, 8, 7, 6, 11])] {
        let mut state = realm();
        let dyrodor = put(&mut state, "Southpaw Dyrodor", player, at(sq, Surface));
        let victims = squares.map(|sq| put(&mut state, "Ten-tonne Slug", 1 - player, at(sq, Surface)));
        if player == 1 { pass_turn(&mut state); }
        act_on(&mut state, player, |a| matches!(a, Action::ActivateAbility { source_id, .. } if *source_id == dyrodor));
        assert!(!state.has_pending_response(), "no choice of side");
        assert_eq!(victims.map(|id| unit(&state, id).damage), [4, 3, 2, 1, 0], "player {player}");
    }
}
