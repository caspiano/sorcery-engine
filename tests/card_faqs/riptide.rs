//! Official FAQs for Riptide.
use crate::support::*;

/// FAQ, Riptide, on a minion with Voidwalk in the void: "No, because minions in the void aren't "aboveground.""
#[test]
fn it_cannot_pull_a_minion_out_of_the_void() {
    let mut state = realm();
    void(&mut state, &[6]);
    let inside = put(&mut state, "Phase Assassin", 1, at(6, Void));
    let above = put(&mut state, "Phase Assassin", 1, at(0, Surface));
    cast_magic(&mut state, "Riptide", Some(1), None);
    let pull = |id| Action::ChooseGenesisTarget { id: Some(id), at: None };
    assert!(!offers(&state, 0).contains(&pull(inside)));
    act(&mut state, 0, pull(above));
    assert_eq!(unit(&state, above).sq, 1);
    assert_eq!((unit(&state, inside).sq, unit(&state, inside).region), (6, Void));
}
