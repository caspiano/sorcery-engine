//! Official FAQs for Land Deed.
use crate::support::*;
use sorcery_engine::engine::CastTarget;

/// FAQ, Land Deed, on a Mountain Giant that carries it: "Land Deed only grants you control of the site that Land Deed
/// occupies."
#[test]
fn a_giant_controls_only_the_one_site_its_deed_is_on() {
    for deed in [11, 12, 16, 17] {
        let mut state = realm();
        for sq in [11, 12] { site(&mut state, sq, 1, "Valley"); }
        let giant = put(&mut state, "Mountain Giant", 0, at(11, Surface));
        let (mine, theirs) = (state.site_owner_mask(0), state.site_owner_mask(1));
        hold(&mut state, 0, "Land Deed");
        let target = CastTarget::Equip { unit_id: giant, at: at(deed, Surface) };
        let cast = Action::cast(CastSource::Hand(0), avatar(&state, 0), None, target);
        act(&mut state, 0, cast);
        assert_eq!(state.site_owner_mask(0), mine | 1 << deed);
        assert_eq!(state.site_owner_mask(1), theirs & !(1 << deed));
    }
}
