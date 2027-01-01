//! Official FAQs for Mask of Mayhem.
use crate::support::*;

/// FAQ, Mask of Mayhem: "If your minion is no longer nearby the Mask, you are not required to attack after moving."
#[test]
fn a_minion_that_walks_away_from_the_mask_need_not_attack() {
    // The Mask is on 6. Square 12 is near it. Square 8 isn't.
    for (dest, forced) in [(12, true), (8, false)] {
        let mut state = realm();
        artifact(&mut state, "Mask of Mayhem", 1, at(6, Surface), None);
        let id = put(&mut state, "Bosk Troll", 0, at(7, Surface));
        for sq in [7, dest] { put(&mut state, "Bosk Troll", 1, at(sq, Surface)); }
        assert!(!offers(&state, 0).contains(&Action::EndTurn), "it must attack");
        act(&mut state, 0, Action::MoveUnit { unit_id: id, dest: at(dest, Surface) });
        let decline = Action::ChooseMoveAttack { attacker_id: id, target: None };
        assert_eq!(offers(&state, 0).contains(&decline), !forced, "to {dest}: {:?}", offers(&state, 0));
        if !forced {
            act(&mut state, 0, decline);
            assert_eq!((unit(&state, id).sq, unit(&state, id).damage), (8, 0));
        }
    }
}
