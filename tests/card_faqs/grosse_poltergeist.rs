//! Official FAQs for Grösse Poltergeist.
use crate::support::*;

fn controller(state: &GameState, id: u16) -> Option<u8> {
    state.realm.controller(id.try_into().unwrap())
}

/// Player 0's Poltergeist on square 7, and player 1's Stagecoach on square 6 with a Sword and Shield there.
fn haunting(conjurer: u8, carried: bool) -> (GameState, Action, u16, u16) {
    let mut state = realm();
    let source_id = put(&mut state, "Grösse Poltergeist", 0, at(7, Surface));
    let coach = put(&mut state, "Stagecoach", 1, at(6, Surface));
    let sword = artifact(&mut state, "Sword and Shield", conjurer, at(6, Surface), carried.then_some(coach));
    let ability = Activation::Printed { slot: 0, target_sq: None, target_unit: Some(sword) };
    (state, Action::ActivateAbility { source_id, ability }, coach, sword)
}

/// FAQ, Grösse Poltergeist: if the unit that carries the animated artifact can also carry minions, "the game rules say
/// that anyone carrying the artifact gains control", but "the controller of Grösse Poltergeist gets control."
#[test]
fn a_carrier_of_minions_does_not_take_control_of_the_artifact() {
    let (mut state, possess, coach, sword) = haunting(1, false);
    act(&mut state, 0, possess);
    pass_turn(&mut state);
    let units = 1 << state.unit_index(sword).unwrap();
    act(&mut state, 1, Action::PickUpCargo { unit_id: coach, artifacts: 0, units });
    assert_eq!((unit(&state, sword).carried_by, controller(&state, sword)), (Some(coach), Some(0)));

    // Without the Poltergeist's ability, the carrier's player controls even an artifact that player 0 conjured.
    let (mut state, _, coach, sword) = haunting(0, false);
    pass_turn(&mut state);
    act(&mut state, 1, Action::PickUp { unit_id: coach, artifact_id: sword });
    assert_eq!((state.artifacts[0].carried_by, controller(&state, sword)), (Some(coach), Some(1)));
}

/// The same answer when the carrier had the artifact before the Poltergeist animated it.
#[test]
fn it_takes_control_of_an_artifact_that_a_carrier_of_minions_already_has() {
    let (mut state, possess, _, sword) = haunting(1, true);
    assert_eq!(controller(&state, sword), Some(1));
    act(&mut state, 0, possess);
    assert_eq!(controller(&state, sword), Some(0));
    assert!(offers(&state, 0).contains(&Action::MoveUnit { unit_id: sword, dest: at(5, Surface) }));
}

/// The same FAQ: "the controller of Grösse Poltergeist gets control", and nothing more, so a unit that can carry minions
/// keeps the artifact. Any other bearer loses it, since it is a minion now.
#[test]
fn a_bearer_keeps_the_artifact_only_if_it_can_carry_minions() {
    for (bearer, keeps) in [("Stagecoach", true), ("Foot Soldier", false)] {
        let mut state = realm();
        let source_id = put(&mut state, "Grösse Poltergeist", 0, at(7, Surface));
        let bearer_id = put(&mut state, bearer, 1, at(6, Surface));
        let sword = artifact(&mut state, "Sword and Shield", 1, at(6, Surface), Some(bearer_id));
        let ability = Activation::Printed { slot: 0, target_sq: None, target_unit: Some(sword) };
        act(&mut state, 0, Action::ActivateAbility { source_id, ability });
        assert_eq!(unit(&state, sword).carried_by, keeps.then_some(bearer_id), "{bearer}");

        // It goes where the Stagecoach goes, and is its equipment again once the Poltergeist has left.
        pass_turn(&mut state);
        act(&mut state, 1, Action::MoveUnit { unit_id: bearer_id, dest: at(11, Surface) });
        while state.has_pending_response() {
            let player = state.action_player();
            act_on(&mut state, player, |action| matches!(action, Action::ChooseMoveAttack { target: None, .. } | Action::Intercept { unit_id: None }));
        }
        assert_eq!(unit(&state, sword).sq, if keeps { 11 } else { 6 }, "{bearer}");
        pass_turn(&mut state);
        cast_magic(&mut state, "Lightning Bolt", Some(7), None);
        assert!(!alive(&state, source_id));
        let left = state.artifacts.iter().find(|artifact| artifact.id == sword).unwrap();
        assert_eq!((left.sq, left.carried_by), if keeps { (11, Some(bearer_id)) } else { (6, None) }, "{bearer}");
    }
}
