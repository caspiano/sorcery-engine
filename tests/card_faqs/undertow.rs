//! Official FAQs for Undertow.
use crate::support::*;

/// FAQ, Undertow, on pulling a unit with Submerge underwater: "No, because it's a 'normal step,' which doesn't allow changing
/// regions."
#[test]
fn it_moves_a_unit_within_its_own_region() {
    for region in [Surface, Underwater] {
        let mut state = realm();
        // Undertow on 14 joins the Ponds on 13 and 9.
        void(&mut state, &[14]);
        let kelpie = put(&mut state, "Coral-Reef Kelpie", 1, at(13, region));
        hold(&mut state, 0, "Undertow");
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 14 });
        act(&mut state, 0, Action::ChooseEntity { entity_id: Some(kelpie) });
        assert_eq!(offers(&state, 0), [Action::ChooseSquare { sq: Some(14) }], "a step is never to the water below it");
        act(&mut state, 0, Action::ChooseSquare { sq: Some(14) });
        assert!(!state.has_pending_response());
        assert_eq!((unit(&state, kelpie).sq, unit(&state, kelpie).region), (14, region));
    }
}
