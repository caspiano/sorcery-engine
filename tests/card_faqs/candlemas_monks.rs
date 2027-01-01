//! Official FAQs for Candlemas Monks.
use crate::support::*;

/// FAQ, Candlemas Monks: "when the deathrite resolves during the end phase it does not cause the game to proceed to the
/// next end phase, as you're already in the end phase."
#[test]
fn dying_in_the_end_phase_does_not_skip_the_opponents_turn() {
    for owner in [0, 1] {
        let mut state = realm();
        let monks = put(&mut state, "Candlemas Monks", owner, at(7, Surface));
        unit_mut(&mut state, monks).damage = 1;
        // At the end of player 0's turn, each other unit here takes 1 damage.
        put(&mut state, "Redbreast Robin", 0, at(7, Surface));
        let turn = state.turn;
        pass_turn(&mut state);
        assert!(!alive(&state, monks));
        assert_eq!((state.turn, state.active_player, state.phase), (turn + 1, 1, Phase::Main));
        // The opponent's turn goes on after an action, and ends only when they end it.
        act(&mut state, 1, Action::AvatarDrawSite);
        assert_eq!((state.turn, state.active_player, state.phase), (turn + 1, 1, Phase::Main));
        pass_turn(&mut state);
        assert_eq!((state.turn, state.active_player), (turn + 2, 0));
    }
}

/// The same Deathrite does end the turn from the main phase.
#[test]
fn dying_in_the_main_phase_ends_the_turn() {
    let mut state = realm();
    let monks = put(&mut state, "Candlemas Monks", 1, at(7, Surface));
    unit_mut(&mut state, monks).damage = 1;
    let turn = state.turn;
    cast_magic(&mut state, "Zap!", Some(7), Some(monks));
    assert!(!alive(&state, monks));
    assert_eq!((state.turn, state.active_player), (turn + 1, 1));
}
