//! Official FAQs for Realm-Eater.
use crate::support::*;

/// FAQ, Realm-Eater: "if you have attacked and destroyed multiple sites you must digest each one."
#[test]
fn it_must_digest_each_site_it_destroyed_before_it_can_move() {
    let mut state = realm_for("Realm-Eater", "Sorcerer");
    let (eater, enemy) = (avatar(&state, 0), avatar(&state, 1));
    unit_mut(&mut state, eater).sq = 12;
    unit_mut(&mut state, enemy).sq = 15;
    for sq in [12, 13] { site(&mut state, sq, 1, "Valley"); }
    let digest = Action::activate(eater, Activation::DigestSite);
    let moves = |state: &GameState| offers(state, 0).iter().any(|action| matches!(action, Action::MoveUnit { unit_id, .. } if *unit_id == eater));
    let round = |state: &mut GameState| for _ in 0..2 { pass_turn(state); };
    assert!(moves(&state) && !offers(&state, 0).contains(&digest));

    for (sq, life) in [(12, 19), (13, 18)] {
        if sq == 13 {
            cast_magic(&mut state, "Blink", None, None);
            act(&mut state, 0, Action::Teleport { unit_id: eater, dest: at(13, Surface) });
            act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook });
        }
        act(&mut state, 0, Action::AttackSite { attacker_id: eater, sq });
        assert!(state.sites[usize::from(sq)].unwrap().is_rubble);
        assert_eq!(unit(&state, enemy).life, life);
        round(&mut state);
        assert!(!moves(&state), "immobile after {sq}");
    }
    act(&mut state, 0, digest);
    assert!(unit(&state, eater).tapped);
    round(&mut state);
    assert!(!moves(&state), "one site is still not digested");
    act(&mut state, 0, digest);
    round(&mut state);
    assert!(moves(&state) && !offers(&state, 0).contains(&digest));
}
