//! Official FAQs for Geyser.
use crate::support::*;

/// FAQ, Geyser: "the minion must be at the site when Geyser resolves to gain Airborne."
#[test]
fn a_minion_that_arrives_afterwards_does_not_gain_airborne() {
    let mut state = realm();
    let [early, late] = [6, 7].map(|sq| put(&mut state, "Bosk Troll", 0, at(sq, Surface)));
    cast_magic(&mut state, "Geyser", Some(6), None);
    act(&mut state, 0, Action::DeclareDrawSplit { sites: 0 });
    act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook });
    act(&mut state, 0, Action::MoveUnit { unit_id: late, dest: at(6, Surface) });
    assert_eq!((unit(&state, early).sq, unit(&state, late).sq), (6, 6));
    let flies = |id| state.unit_keywords(unit(&state, id)).has(Keywords::AIRBORNE);
    assert!(flies(early));
    assert!(!flies(late));
    assert_ne!(state.terrain_masks().water & (1 << 6), 0, "the site is still flooded");
}
