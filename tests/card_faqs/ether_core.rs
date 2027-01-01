//! Official FAQs for Ether Core.
use crate::support::*;

/// FAQ, Ether Core: "If no one is carrying it, it isn't controlled by you. Without a controller, the Ether Core provides mana to no one."
#[test]
fn it_gives_mana_only_to_the_player_whose_unit_carries_it() {
    let mut state = realm();
    void(&mut state, &[6]);
    let monitor = put(&mut state, "Nommo Monitor", 0, at(6, Void));
    let artifact_id = artifact(&mut state, "Ether Core", 0, at(6, Void), None);
    // Player 0 has 14 sites and player 1 has 5.
    let mana = |state: &GameState| [0, 1].map(|player| state.source_mana(player));
    assert_eq!(mana(&state), [14, 5]);
    let available = state.available_mana(0);
    act(&mut state, 0, Action::PickUp { unit_id: monitor, artifact_id });
    assert_eq!(mana(&state), [17, 5]);
    assert_eq!(state.available_mana(0), available + 3);
    act(&mut state, 0, Action::Drop { unit_id: monitor, artifact_id });
    assert_eq!(mana(&state), [14, 5]);

    // Its owner has no claim to it while an enemy carries it.
    let thief = put(&mut state, "Nommo Monitor", 1, at(6, Void));
    pass_turn(&mut state);
    act(&mut state, 1, Action::PickUp { unit_id: thief, artifact_id });
    assert_eq!(mana(&state), [14, 8]);
}
