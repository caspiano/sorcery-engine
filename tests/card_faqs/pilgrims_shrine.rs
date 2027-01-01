//! Official FAQs for Pilgrim's Shrine.
use crate::support::*;

/// FAQ, Pilgrim's Shrine, on a minion that already has a Ward or is Evil: "The Ward remains on the site, as it cannot be transferred."
#[test]
fn its_ward_stays_when_the_leaving_minion_cannot_take_it() {
    let mut state = realm();
    void(&mut state, &[3]);
    hold(&mut state, 0, "Pilgrim's Shrine");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
    assert!(state.sites[3].unwrap().ward);
    for (name, warded, takes_it) in [("Bosk Troll", true, false), ("Vile Imp", false, false), ("Bosk Troll", false, true)] {
        let id = put(&mut state, name, 0, at(3, Surface));
        unit_mut(&mut state, id).ward = warded;
        act(&mut state, 0, Action::MoveUnit { unit_id: id, dest: at(4, Surface) });
        assert_eq!(unit(&state, id).ward, warded || takes_it, "{name}");
        assert_eq!(state.sites[3].unwrap().ward, !takes_it, "{name}");
    }
}
