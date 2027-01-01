//! Official FAQs for Flagellant.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// Player 1 has 10 life and a Flagellant on square 7, with 12 power so that it lives through 5 damage.
/// Player 0 has a Monster there with 5 power.
fn board() -> (GameState, u16, u16) {
    let mut state = realm();
    let enemy = avatar(&state, 1);
    unit_mut(&mut state, enemy).life = 10;
    let flagellant = put(&mut state, "Flagellant", 1, at(7, Surface));
    unit_mut(&mut state, flagellant).power_mod = 10;
    let monster = put(&mut state, "Roaming Monster", 0, at(7, Surface));
    unit_mut(&mut state, monster).power_mod = 1;
    (state, flagellant, monster)
}

/// The Flagellant's damage and its player's life.
fn outcome(state: &GameState, flagellant: u16) -> (i16, i16) {
    (unit(state, flagellant).damage, unit(state, avatar(state, 1)).life)
}

/// FAQ, Flagellant: "If Flagellant takes 5 damage, do I heal more than 1?" "No, just 1. But if Flagellant took 1 damage
/// separately five times, e.g. [...] Arcane Barrage, you would heal 5."
#[test]
fn one_hit_for_5_heals_1_and_5_projectiles_for_1_heal_5() {
    let (mut state, target_id, monster) = board();
    act(&mut state, 0, Action::AttackUnit { attacker_id: monster, target_id });
    assert_eq!(outcome(&state, target_id), (5, 11));

    let (mut state, flagellant, _) = board();
    hold(&mut state, 0, "Arcane Barrage");
    let caster_id = avatar(&state, 0);
    act(&mut state, 0, Action::CastMagicWithX { hand_idx: 0, caster_id, x: 5 });
    act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::North });
    for hit in 1..=5 {
        act(&mut state, 0, Action::ChooseProjectileHit { unit_id: flagellant });
        assert_eq!(outcome(&state, flagellant), (hit, 10 + hit));
    }
    assert!(!state.has_pending_response());
}

/// FAQ, Flagellant: "if Flagellant took 1 damage separately five times, e.g. Abyssal Assault [...], you would heal 5."
/// The points land at the same time, but each is separate damage.
#[test]
fn each_point_of_abyssal_assault_heals_1() {
    let (mut state, flagellant, monster) = board();
    cast_magic(&mut state, "Abyssal Assault", None, None);
    act(&mut state, 0, Action::ChooseUnit { unit_id: monster });
    for _ in 0..5 { act(&mut state, 0, Action::ChooseTarget { target_id: Some(flagellant) }); }
    assert_eq!(outcome(&state, flagellant), (5, 15));
}

/// The same FAQ. Askelon Phoenix's says that with several defenders, each one "that strikes it counts as a separate source".
#[test]
fn two_defenders_that_strike_it_at_once_heal_2() {
    let (mut state, attacker_id, target_id) = board();
    let guard = put(&mut state, "Foot Soldier", 0, at(7, Surface));
    pass_turn(&mut state);
    act(&mut state, 1, Action::AttackUnit { attacker_id, target_id });
    let units = 1 << state.unit_index(guard).unwrap();
    act(&mut state, 0, Action::Defend { units });
    act(&mut state, 0, Action::StayInFight { stay: true });
    while state.has_pending_response() {
        let player = state.action_player();
        let next = offers(&state, player)[0];
        act(&mut state, player, next);
    }
    assert_eq!(outcome(&state, attacker_id), (6, 12));
}
