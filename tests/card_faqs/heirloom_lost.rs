//! Official FAQs for Heirloom Lost.
use crate::support::*;

/// FAQ, Heirloom Lost: "You may play this site to replace an Elite or Unique site, even if that site isn't adjacent to
/// your existing sites."
#[test]
fn it_replaces_an_elite_or_unique_site_far_from_your_own_sites() {
    let mut state = realm();
    void(&mut state, &[5, 6, 7, 8, 9, 10, 11, 12, 13, 14]);
    // Player 1's sites are an Elite one, an Exceptional one, a Unique one and 2 Ordinary ones.
    for (sq, name) in [(15, "Dread Thicket"), (16, "Gnome Hollows"), (19, "City of Glass")] {
        site(&mut state, sq, 1, name);
    }
    site(&mut state, 0, 0, "Garden of Eden");
    for (name, squares) in [("Valley", &[5, 6, 7, 8, 9][..]), ("Heirloom Lost", &[0, 5, 6, 7, 8, 9, 15, 19])] {
        hold(&mut state, 0, name);
        let mut offered: Vec<u8> = offers(&state, 0).into_iter().filter_map(|action| match action {
            Action::AvatarPlaySite { sq, .. } => Some(sq),
            _ => None,
        }).collect();
        offered.sort();
        assert_eq!(offered, squares, "{name}");
    }
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 19 });
    let heirloom = state.sites[19].unwrap();
    assert_eq!((heirloom.card, heirloom.controller), (card("Heirloom Lost"), 1), "under their control");
}
