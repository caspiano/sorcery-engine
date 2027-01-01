//! Official FAQs for Lightning Bolt.
use crate::support::*;

/// FAQ, Lightning Bolt: "Can I lightning bolt the void?" "Yes, but only if the spellcaster is in the void (since Lightning
/// Bolt targets, the spellcaster must be in the same region)."
#[test]
fn it_hits_the_void_only_from_a_spellcaster_in_the_void() {
    for place in [at(6, Surface), at(6, Void)] {
        let mut state = realm();
        void(&mut state, &[8]);
        if place.region == Void { void(&mut state, &[6]); }
        let head = put(&mut state, "Hauntless Head", 0, place);
        let ship = put(&mut state, "Ghost Ship", 1, at(8, Void));
        let slug = put(&mut state, "Ten-tonne Slug", 1, at(12, Surface));
        hold(&mut state, 0, "Lightning Bolt");
        let bolt = |caster_id, sq| Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(sq), target_unit: None };
        let own = avatar(&state, 0);
        let offered = offers(&state, 0);
        let in_void = place.region == Void;
        assert!(!offered.contains(&bolt(own, 8)) && offered.contains(&bolt(own, 12)), "the Avatar is on the surface");
        assert_eq!((offered.contains(&bolt(head, 8)), offered.contains(&bolt(head, 12))), (in_void, !in_void));
        act(&mut state, 0, bolt(head, if in_void { 8 } else { 12 }));
        assert_eq!((unit(&state, ship).damage, unit(&state, slug).damage), if in_void { (3, 0) } else { (0, 3) });
    }
}
