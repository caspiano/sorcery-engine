//! Official FAQs for Druid.
use crate::support::*;

/// A flipped Druid on square 2 with this artifact. It is player 1's turn, with a minion on square 11.
fn flipped_druid(item: &str, entrant: &str) -> (GameState, u16, u16) {
    let mut state = realm_for("Druid", "Sorcerer");
    let druid = avatar(&state, 0);
    artifact(&mut state, item, 0, at(2, Surface), Some(druid));
    act(&mut state, 0, Action::activate(druid, Activation::SummonCompanion));
    assert!(unit(&state, druid).flipped);
    let entrant = put(&mut state, entrant, 1, at(11, Surface));
    pass_turn(&mut state);
    (state, druid, entrant)
}

/// The Druid attacks a minion of this name on its own square.
fn druid_attacks(state: &mut GameState, druid: u16, name: &str) -> u16 {
    pass_turn(state);
    let target_id = put(state, name, 1, at(2, Surface));
    act(state, 0, Action::AttackUnit { attacker_id: druid, target_id });
    target_id
}

/// FAQ, Druid: "Only units can get kill credit, and the site is source of the damage. The triggered ability is the site's
/// ability, not the Druid's." Crown of the Victor gives +3 power to a bearer that has ever killed a minion.
#[test]
fn a_kill_by_the_flip_side_ability_gives_the_druid_no_credit() {
    let (mut state, druid, soldier) = flipped_druid("Crown of the Victor", "Foot Soldier");
    act(&mut state, 1, Action::MoveUnit { unit_id: soldier, dest: at(6, Surface) });
    assert!(!alive(&state, soldier), "the site dealt it 1 damage");
    assert_eq!(state.unit_attack(unit(&state, druid)), 1);

    let struck = druid_attacks(&mut state, druid, "Foot Soldier");
    assert!(!alive(&state, struck));
    assert_eq!(state.unit_attack(unit(&state, druid)), 4, "the Druid's own kill counts");
}

/// FAQ, Druid: "Does the Druid's flip side ability work with Poisonous Dagger?" "No. The site itself gains the ability
/// and is doing the damage."
#[test]
fn a_poisonous_dagger_does_not_make_the_flip_side_damage_lethal() {
    let (mut state, druid, troll) = flipped_druid("Poisonous Dagger", "Bosk Troll");
    act(&mut state, 1, Action::MoveUnit { unit_id: troll, dest: at(6, Surface) });
    assert_eq!(unit(&state, troll).damage, 1);
    act(&mut state, 1, Action::ChooseMoveAttack { attacker_id: troll, target: None });

    let struck = druid_attacks(&mut state, druid, "Bosk Troll");
    assert!(!alive(&state, struck), "1 damage by the Druid itself is lethal");
}
