//! Official FAQs for Chaos Twister.
use crate::support::*;

/// FAQ, Chaos Twister: "Does the minion continue to carry whatever it was carrying?" "Yes."
#[test]
fn the_minion_lands_with_everything_it_was_carrying() {
    let mut landings = 0u32;
    for seed in 1..40 {
        let mut state = realm();
        state.seed = seed;
        let airship = put(&mut state, "Zephyranne Airship", 1, at(7, Surface));
        let rider = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
        unit_mut(&mut state, rider).carried_by = Some(airship);
        // The Sword gives the Airship 4 power, so the Plate prevents the damage of its own landing.
        let gear = ["Flaming Sword", "Plate of the Whale"].map(|name| artifact(&mut state, name, 1, at(7, Surface), Some(airship)));
        cast_magic(&mut state, "Chaos Twister", None, Some(airship));
        let sq = unit(&state, airship).sq;
        assert_eq!((unit(&state, rider).sq, unit(&state, rider).carried_by, unit(&state, rider).damage), (sq, Some(airship), 4));
        for id in gear {
            let item = state.artifacts.iter().find(|item| item.id == id).unwrap();
            assert_eq!((item.sq, item.region, item.carried_by), (sq, Surface, Some(airship)));
        }
        landings |= 1 << sq;
    }
    assert!(landings.count_ones() > 5, "the Airship landed on many squares");
}
