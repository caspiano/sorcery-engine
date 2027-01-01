//! Official FAQs for Whirling Blades.
use crate::support::*;

/// FAQ, Whirling Blades: "Can a unit with move-related abilities (e.g. Airborne) 'take steps' using its ability?" "Yes."
#[test]
fn an_airborne_ally_may_step_diagonally() {
    for (name, flies) in [("Cloud Spirit", true), ("Bosk Troll", false)] {
        let mut state = realm();
        let ally = put(&mut state, name, 0, at(7, Surface));
        let path = [7, 13, 9].map(|sq| put(&mut state, "Foot Soldier", 1, at(sq, Surface)));
        let aside = put(&mut state, "Foot Soldier", 1, at(8, Surface));
        cast_magic(&mut state, "Whirling Blades", None, None);
        act(&mut state, 0, Action::ChooseUnit { unit_id: ally });
        let step = |sq| Action::ChooseDestination { dest: at(sq, Surface) };
        assert!(offers(&state, 0).contains(&step(8)));
        assert_eq!(offers(&state, 0).contains(&step(13)), flies, "{name}");
        if !flies { continue; }
        act(&mut state, 0, step(13));
        act(&mut state, 0, step(9));
        assert!(!state.has_pending_response());
        assert_eq!(unit(&state, ally).sq, 9);
        assert_eq!((path.map(|id| alive(&state, id)), alive(&state, aside)), ([false; 3], true));
    }
}
