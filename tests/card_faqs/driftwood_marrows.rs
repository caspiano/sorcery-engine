//! Official FAQs for Driftwood Marrows.
use crate::support::*;

/// `side` has the Marrows on square 6, and each player has a Kelpie on square 7. All the water is Ponds.
/// Another Kelpie of `side` on square 9 is too far away.
fn board(side: u8) -> (GameState, [u16; 4]) {
    let mut state = realm();
    for sq in [6, 7, 11, 12] { site(&mut state, sq, 0, "Pond"); }
    let marrows = put(&mut state, "Driftwood Marrows", side, at(6, Surface));
    let ally = put(&mut state, "Coral-Reef Kelpie", side, at(7, Surface));
    let enemy = put(&mut state, "Coral-Reef Kelpie", 1 - side, at(7, Surface));
    let far = put(&mut state, "Coral-Reef Kelpie", side, at(9, Surface));
    (state, [marrows, ally, enemy, far])
}

/// FAQ, Driftwood Marrows: "Allies which are nearby to the Marrows, including themselves, can't be forcibly submerged,
/// e.g. Atlantean Fate, Drown, Call of the Sea, etc."
#[test]
fn nearby_allies_and_the_marrows_themselves_cannot_be_submerged_by_force() {
    for side in [0, 1] {
        for (target, expected) in [(0, Surface), (1, Surface), (2, Underwater), (3, Underwater)] {
            let (mut state, units) = board(side);
            cast_magic(&mut state, "Drown", None, Some(units[target]));
            assert_eq!(unit(&state, units[target]).region, expected, "Drown on unit {target}, side {side}");
        }
        let (mut state, [marrows, ally, enemy, _]) = board(side);
        cast_aura(&mut state, "Atlantean Fate", 6);
        assert_eq!([marrows, ally, enemy].map(|id| unit(&state, id).region), [Surface, Surface, Underwater], "Fate, side {side}");

        let (mut state, [marrows, ally, enemy, _]) = board(side);
        cast_magic(&mut state, "Call of the Sea", Some(7), None);
        assert_eq!(unit(&state, marrows).sq, 7, "the step is not a submerge");
        assert_eq!([marrows, ally, enemy].map(|id| unit(&state, id).region), [Surface, Surface, Underwater], "Call, side {side}");
    }
}

/// FAQ, Driftwood Marrows: "Nearby allies can still choose to submerge when taking their own steps via their own submerge ability."
#[test]
fn a_nearby_ally_can_still_submerge_by_its_own_step() {
    let (mut state, [_, ally, ..]) = board(0);
    act(&mut state, 0, Action::MoveUnit { unit_id: ally, dest: at(7, Underwater) });
    assert_eq!((unit(&state, ally).sq, unit(&state, ally).region), (7, Underwater));
}
