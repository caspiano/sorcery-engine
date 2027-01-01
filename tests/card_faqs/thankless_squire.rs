//! Official FAQs for Thankless Squire.
use crate::support::*;

fn can_move(state: &GameState, id: u16) -> bool {
    offers(state, 0).iter().any(|a| match *a {
        Action::MoveUnit { unit_id, .. } => unit_id == id,
        // An empty path only taps the unit where it is.
        Action::MoveByPath { unit_id, path, .. } => unit_id == id && !path.is_empty(),
        Action::MoveAndAttack { attacker_id, .. } => attacker_id == id,
        _ => false,
    })
}

/// FAQ, Thankless Squire, once he carries no more Lances: "Yes, he's very tired and in need of a rest."
#[test]
fn he_is_still_immobile_after_he_delivers_his_lances() {
    let mut state = realm();
    let squire = put(&mut state, "Thankless Squire", 0, at(7, Surface));
    let knight = put(&mut state, "Ogre Goons", 0, at(7, Surface));
    let carried = |state: &GameState, id| state.artifacts.iter().filter(|a| a.carried_by == Some(id)).count();
    assert_eq!(carried(&state, squire), 3);
    let lances: Vec<_> = state.artifacts.iter().map(|lance| lance.id).collect();
    let cargo = Picks::new(&lances).unwrap();
    act(&mut state, 0, Action::DropCargo { unit_id: squire, cargo });
    act(&mut state, 0, Action::PickUpCargo { unit_id: knight, cargo });
    assert_eq!([squire, knight].map(|id| carried(&state, id)), [0, 3]);
    assert_eq!([squire, knight].map(|id| can_move(&state, id)), [false, true]);
}
