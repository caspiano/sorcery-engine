//! Official FAQs for Balor of the Evil Eye.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// FAQ, Balor of the Evil Eye: "Yes, one unit at each location in every square in the cardinal direction chosen!
/// This will include surface and subsurface of sites, as well as the void."
#[test]
fn he_hurts_one_unit_above_and_below_each_site_and_in_each_void() {
    let mut state = realm();
    void(&mut state, &[7]);
    let balor = put(&mut state, "Balor of the Evil Eye", 0, at(5, Surface));
    let mut foe = |(sq, region)| put(&mut state, if region == Underground { "Croll Morlocks" } else { "Nommo Monitor" }, 1, at(sq, region));
    let seen = [(6, Surface), (6, Underground), (7, Void), (8, Surface), (8, Underground), (9, Surface), (9, Underwater)].map(&mut foe);
    let unseen = [(5, Underwater), (11, Surface)].map(&mut foe);
    act(&mut state, 0, Action::ActivateAbility { source_id: balor, ability: Activation::Aim(CardinalDirection::East) });
    assert_eq!(seen.map(|id| unit(&state, id).damage), [2; 7]);
    assert_eq!(unseen.map(|id| unit(&state, id).damage), [0; 2]);
}
