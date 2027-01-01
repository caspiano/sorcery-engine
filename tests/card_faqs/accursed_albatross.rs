//! Official FAQs for Accursed Albatross.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// FAQ, Accursed Albatross: "The minions near the killer die."
#[test]
fn it_kills_the_allies_near_the_killer_and_not_those_near_itself() {
    let mut state = realm();
    let killer = put(&mut state, "The White Death", 0, at(5, Surface));
    let albatross = put(&mut state, "Accursed Albatross", 1, at(8, Surface));
    let [near_killer, near_albatross] = [10, 9].map(|sq| put(&mut state, "Foot Soldier", 0, at(sq, Surface)));
    let enemy_near_killer = put(&mut state, "Foot Soldier", 1, at(10, Surface));
    act(&mut state, 0, Action::ShootRanged { unit_id: killer, direction: CardinalDirection::East });
    assert_eq!([albatross, near_killer].map(|id| alive(&state, id)), [false; 2]);
    assert_eq!([killer, near_albatross, enemy_near_killer].map(|id| alive(&state, id)), [true; 3]);
}
