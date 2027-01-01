//! Official FAQs for Selfsame Simulacrum.
use crate::support::*;

/// FAQ, Selfsame Simulacrum: "Without Submerge / Burrowing / Voidwalk when it's cast, Selfsame Simulacrum can't use those
/// abilities to change where it's summoned."
#[test]
fn it_enters_on_the_surface_whatever_it_copies() {
    for (name, below) in [("Coral-Reef Kelpie", at(13, Underwater)), ("Cave Trolls", at(12, Underground)), ("Barging Barghest", at(8, Void))] {
        let mut state = realm();
        if below.region == Void { void(&mut state, &[8]); }
        let original = put(&mut state, name, 1, at(7, Surface));
        let cast = |place: Loc| Action::CastMinion { hand_idx: 0, sq: place.sq, region: place.region };
        hold(&mut state, 0, name);
        assert!(offers(&state, 0).contains(&cast(below)), "{name} itself can enter at {below:?}");
        hold(&mut state, 0, "Selfsame Simulacrum");
        assert!(!offers(&state, 0).contains(&cast(below)), "a copy of {name} can't");

        act(&mut state, 0, cast(at(6, Surface)));
        act(&mut state, 0, Action::ChooseEntity { entity_id: Some(original) });
        let copy = unit(&state, named(&state, name));
        assert_eq!((copy.physical_card(), copy.sq, copy.region), (card("Selfsame Simulacrum"), 6, Surface));
    }
}

/// FAQ, Selfsame Simulacrum, on a Silence aura: "Selfsame Simulacrum remains a copy, but any abilities that were printed on the
/// original copy are now ignored."
#[test]
fn a_silenced_copy_stays_a_copy_without_the_copied_abilities() {
    let mut state = realm();
    let original = put(&mut state, "Plumed Pegasus", 1, at(13, Surface));
    hold(&mut state, 0, "Selfsame Simulacrum");
    act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 12, region: Surface });
    act(&mut state, 0, Action::ChooseEntity { entity_id: Some(original) });
    let copy = named(&state, "Plumed Pegasus");
    unit_mut(&mut state, copy).entered_turn = 1;
    let diagonal = Action::MoveUnit { unit_id: copy, dest: at(8, Surface) };
    assert!(offers(&state, 0).contains(&diagonal), "the copy is Airborne");

    cast_aura(&mut state, "Silence", 11);
    assert!(!offers(&state, 0).contains(&diagonal), "the copied Airborne is ignored");
    let silenced = unit(&state, copy);
    assert_eq!((silenced.card, silenced.physical_card()), (card("Plumed Pegasus"), card("Selfsame Simulacrum")));
    assert_eq!(state.unit_attack(silenced), 3);
    assert!(state.unit_keywords(unit(&state, original)).has(Keywords::AIRBORNE), "the original is outside the aura");
}
