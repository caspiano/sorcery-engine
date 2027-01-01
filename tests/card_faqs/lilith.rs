//! Official FAQs for Lilith.
use crate::support::*;

/// FAQ, Lilith, on summoning a minion with an end of turn ability such as Infernal Legion: "Their ability will not trigger
/// this turn."
#[test]
fn an_infernal_legion_she_summons_burns_nobody_until_her_next_turn_ends() {
    let mut state = realm();
    let lilith = put(&mut state, "Lilith", 0, at(7, Surface));
    let soldier = put(&mut state, "Foot Soldier", 1, at(8, Surface));
    state.players[1].spellbook.push(card("Infernal Legion"));
    act(&mut state, 0, Action::EndTurn);
    let legion = named(&state, "Infernal Legion");
    assert_eq!((unit(&state, legion).controller, unit(&state, legion).sq), (0, 7));
    assert!(!state.has_pending_response() && state.turn == 6, "the turn is over");
    assert!(alive(&state, lilith) && alive(&state, soldier));

    // The Legion is there when the next turn ends, so now it burns both.
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook });
    pass_turn(&mut state);
    act(&mut state, 0, Action::EndTurn);
    act(&mut state, 0, Action::OrderEndTrigger { source_id: legion });
    assert!(!alive(&state, lilith) && !alive(&state, soldier));
}
