//! Official FAQs for Hemogoblet.
use crate::support::*;
use sorcery_engine::engine::PowerGain;

/// FAQ, Hemogoblet: "Can I attempt to fill the Hemogoblet if it's already full?" "No, you must empty it first."
#[test]
fn a_full_goblet_must_be_emptied_before_it_is_filled_again() {
    let mut state = realm();
    let bearer = avatar(&state, 0);
    let goblet = artifact(&mut state, "Hemogoblet", 0, at(2, Surface), Some(bearer));
    let [first, second] = ["Bosk Troll", "Wild Boars"].map(|name| put(&mut state, name, 0, at(2, Surface)));
    let fill = |unit_id| Action::activate(goblet, Activation::StorePower { unit_id });
    let empty = Action::activate(goblet, Activation::SpendPower(PowerGain::Mana));
    let next_turn = |state: &mut GameState| {
        pass_turn(state);
        pass_turn(state);
    };
    assert!(offers(&state, 0).contains(&fill(second)));
    assert!(!offers(&state, 0).contains(&empty));
    act(&mut state, 0, fill(first));
    next_turn(&mut state);
    assert!(!offers(&state, 0).contains(&fill(second)), "it is full");
    let mana = state.available_mana(0);
    act(&mut state, 0, empty);
    assert_eq!(state.available_mana(0), mana + 3);
    next_turn(&mut state);
    assert!(!offers(&state, 0).contains(&empty));
    act(&mut state, 0, fill(second));
    assert!(!alive(&state, second));
}
