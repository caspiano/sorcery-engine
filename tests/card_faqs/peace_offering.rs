//! Official FAQs for Peace Offering.
use crate::support::*;

/// Player 0 flies the Peace Offering onto the other player's site and gives it to them.
/// Returns it, and a pair of enemies that stand together on square 14.
fn give(state: &mut GameState) -> (u16, u16, u16) {
    let offering = put(state, "Peace Offering", 0, at(14, Surface));
    let mine = put(state, "Bosk Troll", 0, at(14, Surface));
    let theirs = put(state, "Bosk Troll", 1, at(14, Surface));
    act(state, 0, Action::MoveUnit { unit_id: offering, dest: at(19, Surface) });
    act(state, 0, Action::ChooseEntity { entity_id: Some(offering) });
    (offering, mine, theirs)
}

/// FAQ, Peace Offering: "If the other player does not end up controlling the Peace Offering after the ability resolves
/// and passives are applied, you have not successfully given it to them, and they will be free to attack you."
#[test]
fn a_gift_that_king_arthur_stops_gives_no_truce() {
    for arthur in [false, true] {
        let mut state = realm();
        if arthur { put(&mut state, "King Arthur", 0, at(0, Surface)); }
        let (offering, mine, theirs) = give(&mut state);
        assert_eq!(unit(&state, offering).controller, u8::from(!arthur));
        // Still player 0's, it may attack where it arrived.
        if arthur { act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: offering, target: None }); }
        pass_turn(&mut state);
        let attack = Action::AttackUnit { attacker_id: theirs, target_id: mine };
        assert_eq!(offers(&state, 1).contains(&attack), arthur, "King Arthur: {arthur}");
    }
}

/// FAQ, Peace Offering: "once the Peace Offering has been given to your opponent, they can't attack you next turn,
/// regardless of what happens to the Peace Offering after that."
#[test]
fn the_truce_holds_after_it_leaves_the_realm() {
    let mut state = realm();
    let (offering, mine, theirs) = give(&mut state);
    cast_magic(&mut state, "Zap!", Some(19), Some(offering));
    assert!(!alive(&state, offering));
    assert!(state.players[0].cemetery.contains(&card("Peace Offering")));
    let attack = Action::AttackUnit { attacker_id: theirs, target_id: mine };
    pass_turn(&mut state);
    assert!(!offers(&state, 1).contains(&attack), "the truce");
    pass_turn(&mut state);
    pass_turn(&mut state);
    assert!(offers(&state, 1).contains(&attack), "only their next turn");
}
