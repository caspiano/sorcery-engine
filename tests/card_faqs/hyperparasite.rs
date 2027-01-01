//! Official FAQs for Hyperparasite.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// This player's Hyperparasite carries player 0's Bosk Troll on square 6. It is player 0's main phase.
fn carrying(player: u8) -> (GameState, u16, u16) {
    let mut state = realm();
    let parasite = put(&mut state, "Hyperparasite", player, at(6, Surface));
    let troll = put(&mut state, "Bosk Troll", 0, at(6, Surface));
    state.active_player = player;
    let units = 1 << state.unit_index(troll).unwrap();
    act(&mut state, player, Action::PickUpCargo { unit_id: parasite, artifacts: 0, units });
    state.active_player = 0;
    assert_eq!((unit(&state, troll).carried_by, unit(&state, troll).is_disabled()), (Some(parasite), true));
    (state, parasite, troll)
}

fn can_step(state: &GameState, unit_id: u16) -> bool {
    offers(state, 0).contains(&Action::MoveUnit { unit_id, dest: at(7, Surface) })
}

/// FAQ, Hyperparasite: when it is Silenced or Disabled, "that minion is no longer carried, and no longer disabled by
/// this ability."
#[test]
fn a_silenced_or_disabled_parasite_lets_its_minion_go() {
    for spell in ["Silence", "Freeze"] {
        let (mut state, parasite, troll) = carrying(1);
        assert!(!can_step(&state, troll));
        if spell == "Silence" {
            cast_aura(&mut state, spell, 6);
            assert!(unit(&state, parasite).silenced);
        } else {
            cast_magic(&mut state, spell, None, Some(parasite));
            assert!(unit(&state, parasite).is_disabled());
        }
        assert_eq!((unit(&state, troll).carried_by, unit(&state, troll).is_disabled()), (None, false), "{spell}");
        assert!(can_step(&state, troll), "{spell}");
    }
}

/// FAQ, Hyperparasite: "It cannot take its own steps while carrying a minion. It can still be moved by force."
#[test]
fn a_drag_moves_it_together_with_its_minion() {
    let (mut state, parasite, troll) = carrying(0);
    assert!(!can_step(&state, parasite));
    put(&mut state, "Brown Bears", 1, at(8, Surface));
    cast_magic(&mut state, "Grapple Shot", None, None);
    act(&mut state, 0, Action::ChooseUnit { unit_id: parasite });
    act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::East });
    act(&mut state, 0, Action::ChooseTarget { target_id: None });
    assert_eq!((unit(&state, parasite).sq, unit(&state, troll).sq), (8, 8));
    assert_eq!((unit(&state, troll).carried_by, unit(&state, troll).is_disabled()), (Some(parasite), true));
}
