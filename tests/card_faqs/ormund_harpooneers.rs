//! Official FAQs for Ormund Harpooneers.
use crate::support::*;

/// FAQ, Ormund Harpooneers: "the Harpooneers can be in any region (surface, underground, underwater, or in the void)."
/// The Water site "does not need to be in the same region" either. The minion "will get pulled to the Harpooneers' location."
#[test]
fn they_harpoon_from_any_region() {
    for (terrain, region) in [(Some("Valley"), Surface), (Some("Valley"), Underground), (Some("Pond"), Underwater), (None, Void)] {
        for (beside, depth) in [("Pond", Surface), ("Pond", Underwater), ("Valley", Surface), ("Valley", Underground)] {
            let mut state = realm();
            match terrain {
                Some(name) => site(&mut state, 7, 0, name),
                None => void(&mut state, &[7]),
            }
            site(&mut state, 8, 1, beside);
            let source_id = put(&mut state, "Ormund Harpooneers", 0, at(7, region));
            let victim = put(&mut state, "Bosk Troll", 1, at(8, depth));
            for id in [source_id, victim] {
                unit_mut(&mut state, id).extra_keywords.0 |= Keywords::BURROWING | Keywords::SUBMERGE | Keywords::VOIDWALK;
            }
            let pull = Action::ActivateAbility { source_id, ability: Activation::PullUnit { unit_id: victim } };
            assert_eq!(offers(&state, 0).contains(&pull), beside == "Pond", "from {region:?} at {beside} {depth:?}");
            if beside == "Pond" {
                act(&mut state, 0, pull);
                let pulled = unit(&state, victim);
                assert_eq!((pulled.sq, pulled.region, pulled.damage), (7, region, 1), "from {depth:?}");
            }
        }
    }
}
