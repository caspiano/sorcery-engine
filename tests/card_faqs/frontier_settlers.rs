//! Official FAQs for Frontier Settlers.
use crate::support::*;

/// FAQ, Frontier Settlers: "Can Frontier Settlers play a site that isn't adjacent to your other sites?" "Yes."
#[test]
fn their_site_need_not_be_adjacent_to_your_other_sites() {
    let mut state = realm();
    // Player 0 has only the bottom row. Square 14 is beside 3 enemy sites.
    for sq in 5..20 { site(&mut state, sq, 1, "Valley"); }
    void(&mut state, &[5, 14]);
    let settlers = put(&mut state, "Frontier Settlers", 0, at(13, Surface));
    hold(&mut state, 0, "Pond");
    let play = |sq| Action::AvatarPlaySite { hand_idx: 0, sq };
    let offered = offers(&state, 0);
    assert!(offered.contains(&play(5)) && !offered.contains(&play(14)), "the Avatar needs an adjacent site");
    act(&mut state, 0, Action::activate(settlers, Activation::PlayAtlas { sq: 14, copy_from: None }));
    let site = state.sites[14].unwrap();
    assert_eq!((site.card, site.controller), (card("Valley"), 0));
    assert_eq!(unit(&state, settlers).sq, 14);
}
