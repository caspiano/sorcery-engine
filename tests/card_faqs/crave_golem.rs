//! Official FAQs for Crave Golem.
use crate::support::*;

/// FAQ, Crave Golem: "Can Crave Golem attack itself?" "No, per normal attack restrictions"
#[test]
fn it_never_attacks_itself() {
    for seed in 1..40 {
        let mut state = realm();
        state.seed = seed;
        let golem = put(&mut state, "Crave Golem", 0, at(6, Surface));
        let mut alone = state.clone();
        pass_turn(&mut alone);
        assert_eq!((unit(&alone, golem).sq, unit(&alone, golem).damage, unit(&alone, golem).tapped), (6, 0, false));

        // It attacks a minion at its own location, even an ally, and only that one.
        let prey = put(&mut state, "Foot Soldier", 0, at(6, Surface));
        pass_turn(&mut state);
        assert!(!alive(&state, prey));
        assert_eq!((unit(&state, golem).sq, unit(&state, golem).damage), (6, 1));
    }
}

/// FAQ, Crave Golem: "When it attacks, do normal combat rules apply with defending?" "Yes."
#[test]
fn its_attack_can_be_defended() {
    let mut state = realm();
    let golem = put(&mut state, "Crave Golem", 0, at(6, Surface));
    let prey = put(&mut state, "Foot Soldier", 1, at(7, Surface));
    let guard = put(&mut state, "Ten-tonne Slug", 1, at(8, Surface));
    act(&mut state, 0, Action::EndTurn);
    let mut undefended = state.clone();
    act(&mut undefended, 1, Action::Defend { units: 0 });
    assert!(!alive(&undefended, prey));
    assert_eq!((unit(&undefended, golem).damage, unit(&undefended, guard).sq), (1, 8));

    // The defender taps, moves in and takes the place of the minion that was attacked.
    let units = 1 << state.unit_index(guard).unwrap();
    act(&mut state, 1, Action::Defend { units });
    act(&mut state, 1, Action::StayInFight { stay: false });
    assert!(!alive(&state, golem), "the Slug strikes back for 7");
    let defender = unit(&state, guard);
    assert_eq!((defender.sq, defender.damage, defender.tapped), (7, 3, true));
    assert_eq!(unit(&state, prey).damage, 0);
}
