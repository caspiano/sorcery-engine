//! Official FAQs for Cone of Flame, shared with Craterize.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// FAQ, Cone of Flame: a site past the void is affected, "because it's the same region as the spell effect, even though
/// it's separated by void."
#[test]
fn the_cone_reaches_a_site_past_the_void() {
    let mut state = realm();
    void(&mut state, &[7, 11, 12, 13, 15, 16, 18, 19]);
    let beyond = put(&mut state, "Ten-tonne Slug", 1, at(17, Surface));
    let between = put(&mut state, "Shoggoth", 1, at(12, Void));
    cast_magic(&mut state, "Cone of Flame", None, None);
    act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::North });
    assert_eq!([beyond, between].map(|id| unit(&state, id).damage), [1, 0]);
}

/// FAQ, Craterize: the same answer.
#[test]
fn a_crater_reaches_a_site_past_the_void() {
    let mut state = realm();
    void(&mut state, &[3, 8, 9, 13, 18, 19]);
    let beyond = put(&mut state, "Ten-tonne Slug", 1, at(14, Surface));
    let below = put(&mut state, "Dirium Fomorians", 1, at(14, Underground));
    let between = put(&mut state, "Shoggoth", 1, at(13, Void));
    state.players[0].hand = vec![card("Craterize"), card("Valley")];
    let caster_id = avatar(&state, 0);
    act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(12), target_unit: None });
    assert!(state.sites[12].unwrap().is_rubble);
    assert_eq!([beyond, below, between].map(|id| unit(&state, id).damage), [4, 4, 0]);
}
