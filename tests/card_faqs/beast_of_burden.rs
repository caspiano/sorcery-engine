//! Official FAQs for Beast of Burden.
use crate::support::*;

/// FAQ, Beast of Burden, Phantom Steed and Zephyranne Airship: "Only the minions you're directly carrying count against your limit."
#[test]
fn a_carried_carriers_load_does_not_count_against_the_limit() {
    let mut state = realm();
    let mut ally = |name| put(&mut state, name, 0, at(6, Surface));
    let [beast, steed, airship] = ["Beast of Burden", "Phantom Steed", "Zephyranne Airship"].map(&mut ally);
    let riders = ["Foot Soldier"; 2].map(&mut ally);
    let spare = ally("Foot Soldier");
    let load = |unit_id, ids: &[u16]| Action::PickUpCargo { unit_id, cargo: Picks::new(ids).unwrap() };
    act(&mut state, 0, load(beast, &riders));
    assert!(offers(&state, 0).contains(&load(steed, &[spare])));
    act(&mut state, 0, load(steed, &[beast]));
    assert!(!offers(&state, 0).contains(&load(steed, &[spare])), "the Steed may carry one minion");
    act(&mut state, 0, load(airship, &[steed, spare]));
    act(&mut state, 0, Action::MoveUnit { unit_id: airship, dest: at(8, Surface) });
    let places = [airship, steed, spare, beast, riders[0], riders[1]].map(|id| (unit(&state, id).sq, unit(&state, id).carried_by));
    assert_eq!(places, [(8, None), (8, Some(airship)), (8, Some(airship)), (8, Some(steed)), (8, Some(beast)), (8, Some(beast))]);
}
