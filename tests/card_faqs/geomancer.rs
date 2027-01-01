//! Official FAQs for Geomancer.
use crate::support::*;

/// FAQ, Geomancer: "You only place a rubble if you play an Earth site using the first ability."
#[test]
fn replacing_rubble_with_an_earth_site_places_no_new_rubble() {
    for first_ability in [true, false] {
        let mut state = realm_for("Geomancer", "Sorcerer");
        site(&mut state, 3, 0, "Rubble");
        state.sites[3].as_mut().unwrap().is_rubble = true;
        void(&mut state, &[1, 7]);
        hold(&mut state, 0, "Valley");
        act(&mut state, 0, if first_ability {
            Action::AvatarPlaySite { hand_idx: 0, sq: 1 }
        } else {
            Action::AvatarPlayAtlasSite { sq: 3 }
        });
        let at = |sq: usize| state.sites[sq].map(|site| (site.card, site.is_rubble));
        let (valley, rubble) = (Some((card("Valley"), false)), Some((card("Rubble"), true)));
        let expected = if first_ability { [valley, rubble, rubble] } else { [None, valley, None] };
        assert_eq!([1, 3, 7].map(at), expected, "first ability: {first_ability}");
        assert!(!state.has_pending_response());
    }
}
