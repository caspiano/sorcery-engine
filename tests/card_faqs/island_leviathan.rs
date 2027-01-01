//! Official FAQs for Island Leviathan.
use crate::support::*;

/// FAQ, Island Leviathan: "If the flooded Rubble gets replaced with a site, is the new site also flooded?" "No."
#[test]
fn a_site_that_replaces_the_flooded_rubble_is_not_flooded() {
    let mut state = realm();
    for sq in 0..10 { site(&mut state, sq, 0, "Pond"); }
    site(&mut state, 7, 0, "Island Leviathan");
    act(&mut state, 0, Action::TransformSite { sq: 7 });
    let is_water = |state: &GameState| state.terrain_masks().water & 1 << 7 != 0;
    assert!(state.sites[7].unwrap().card == card("Rubble") && is_water(&state), "the Rubble is flooded");
    let water = state.thresholds_of(0).water;
    hold(&mut state, 0, "Valley");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    assert_eq!(state.sites[7].unwrap().card, card("Valley"));
    assert!(!is_water(&state));
    assert_eq!(state.thresholds_of(0).water, water, "the Valley gives no water");
}
