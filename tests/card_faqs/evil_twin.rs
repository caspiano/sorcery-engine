//! Official FAQs for Evil Twin.
use crate::support::*;

/// FAQ, Evil Twin: "The Evil Twin only gains the abilities as enters the realm, and you must declare its summoning
/// location at the time you cast it, before it enters."
#[test]
fn it_cannot_be_summoned_underground_to_copy_a_root_spider() {
    let mut state = realm();
    let original = put(&mut state, "Root Spider", 1, at(16, Surface));
    let places = |state: &mut GameState, name: &str| {
        hold(state, 0, name);
        offers(state, 0).into_iter().filter_map(|action| match action {
            Action::CastMinion { sq, region, .. } => Some((sq, region)),
            _ => None,
        }).collect::<Vec<_>>()
    };
    assert!(places(&mut state, "Root Spider").contains(&(4, Underground)));
    let twin = places(&mut state, "Evil Twin");
    assert!(twin.contains(&(4, Surface)) && twin.iter().all(|&(_, region)| region == Surface), "{twin:?}");

    // Once it has entered, the copy has Burrowing.
    act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 4, region: Surface });
    act(&mut state, 0, Action::ChooseEntity { entity_id: Some(original) });
    let copy = state.units.iter().find(|unit| unit.sq == 4).unwrap().id;
    assert_eq!(unit(&state, copy).card, card("Root Spider"));
    pass_turn(&mut state);
    pass_turn(&mut state);
    act(&mut state, 0, Action::MoveUnit { unit_id: copy, dest: at(4, Underground) });
    assert_eq!(unit(&state, copy).region, Underground);
}
