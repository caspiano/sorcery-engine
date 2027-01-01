//! Official FAQs for Guile Sirens.
use crate::support::*;

/// Player 1's Sirens and a Foot Soldier on square 6, with player 0's Bosk Trolls on these squares.
fn lair(trolls: &[u8]) -> (GameState, u16, Vec<u16>) {
    let mut state = realm();
    let sirens = put(&mut state, "Guile Sirens", 1, at(6, Surface));
    put(&mut state, "Foot Soldier", 1, at(6, Surface));
    let trolls = trolls.iter().map(|&sq| put(&mut state, "Bosk Troll", 0, at(sq, Surface))).collect();
    (state, sirens, trolls)
}

fn intercepts(state: &GameState) -> bool {
    offers(state, 1).iter().any(|action| matches!(action, Action::Intercept { unit_id: Some(_) }))
}

/// FAQ, Guile Sirens: "Does it tap the target minion? Can this movement be intercepted?" "No and no. This isn't the
/// Move and Attack basic ability".
#[test]
fn the_forced_step_does_not_tap_and_cannot_be_intercepted() {
    let (start, sirens, trolls) = lair(&[7]);
    let troll = trolls[0];

    // The same step with Move and Attack.
    let mut state = start.clone();
    act(&mut state, 0, Action::MoveUnit { unit_id: troll, dest: at(6, Surface) });
    act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: troll, target: None });
    assert!(unit(&state, troll).tapped && intercepts(&state));

    let mut state = start;
    act(&mut state, 0, Action::EndTurn);
    act(&mut state, 1, Action::OrderStartTargetedTrigger { source_id: sirens, target_id: troll });
    assert_eq!((unit(&state, troll).sq, unit(&state, troll).tapped), (6, false));
    assert!(!intercepts(&state));
    assert!(offers(&state, 1).contains(&Action::DrawChoice { deck: DeckChoice::Spellbook }), "the turn goes on");
}

/// FAQ, Guile Sirens: "Is the ability mandatory?" "Yes. It doesn't use the word 'may.'"
#[test]
fn the_step_cannot_be_declined() {
    for squares in [&[][..], &[7], &[7, 11]] {
        let (mut state, sirens, trolls) = lair(squares);
        act(&mut state, 0, Action::EndTurn);
        if !trolls.is_empty() {
            let lures: Vec<_> = trolls.iter().map(|&target_id| Action::OrderStartTargetedTrigger { source_id: sirens, target_id }).collect();
            assert_eq!(offers(&state, 1), lures, "only a choice of targets");
            act(&mut state, 1, lures[0]);
        }
        let draws = offers(&state, 1);
        assert!(draws.iter().all(|action| matches!(action, Action::DrawChoice { .. })), "{squares:?}: {draws:?}");
        let moved = trolls.iter().filter(|&&id| unit(&state, id).sq == 6).count();
        assert_eq!(moved, trolls.len().min(1), "{squares:?}");
    }
}
