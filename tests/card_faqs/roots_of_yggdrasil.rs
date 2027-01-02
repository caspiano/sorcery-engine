//! Official FAQs for Roots of Yggdrasil.
use crate::support::*;

/// FAQ, Roots of Yggdrasil, on destroyed Rubble: "Nothing (it turns into more Rubble, and thus doesn't change)."
#[test]
fn destroyed_rubble_does_not_change() {
    let mut state = realm();
    site(&mut state, 12, 0, "Roots of Yggdrasil");
    site(&mut state, 7, 0, "Valley");
    let ally = put(&mut state, "Bosk Troll", 0, at(7, Surface));
    cast_magic(&mut state, "Raze", Some(7), Some(ally));
    let rubble = state.sites[7].unwrap();
    assert!(rubble.is_rubble && !state.sites[12].unwrap().is_rubble);

    let ally = put(&mut state, "Bosk Troll", 0, at(12, Surface));
    cast_magic(&mut state, "Raze", Some(12), Some(ally));
    assert!(state.sites[12].unwrap().is_rubble, "the Roots are destroyed, and so is everything else");
    let after = state.sites[7].unwrap();
    assert_eq!((after.card, after.is_rubble, after.sq), (rubble.card, true, 7));
    for player in [0, 1] { assert_eq!(state.site_owner_mask(player), 0, "nobody controls a site"); }
}
