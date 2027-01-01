//! Official FAQs for River of Flame.
use crate::support::*;

/// FAQ, River of Flame, on a spell it casts from the surface with Maddening Bells underground: "Yes! Those bells are so loud
/// (and still nearby the caster)."
#[test]
fn maddening_bells_underground_tax_its_surface_spells() {
    for (bells, paid) in [(at(12, Underground), 5), (at(12, Surface), 5), (at(10, Underground), 3)] {
        for region in [Surface, Underground] {
            let mut state = realm();
            site(&mut state, 7, 0, "River of Flame");
            artifact(&mut state, "Maddening Bells", 1, bells, None);
            let bears = put(&mut state, if region == Surface { "Brown Bears" } else { "Sand Worm" }, 1, at(8, region));
            hold(&mut state, 0, "Minor Explosion");
            let mana = state.available_mana(0);
            act(&mut state, 0, Action::CastSiteMagic { hand_idx: 0, sq: 7, region, target_sq: Some(8) });
            assert_eq!(mana - state.available_mana(0), paid, "{bells:?}, cast from {region:?}");
            assert_eq!(unit(&state, bears).damage, 3);
        }
    }
}
