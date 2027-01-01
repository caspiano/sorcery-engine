//! Official FAQs for Chaoswish.
use crate::support::*;
use sorcery_engine::engine::{CastDeclaration, CastTarget, OptionalEffect, Spellcaster};

const COPY: Action = Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: true };
const NO_COPY: Action = Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false };

/// Player 0's Kythera Mechanism picks the random spell. Both players have the threshold for Chaoswish.
fn fated() -> GameState {
    let mut state = realm();
    for sq in [16, 18] { site(&mut state, sq, 1, "Pond"); }
    let own = avatar(&state, 0);
    artifact(&mut state, "Kythera Mechanism", 0, at(2, Surface), Some(own));
    state
}

/// `seat` takes the choices of a Chaoswish that `player`'s Avatar casts, up to the spell it finds.
#[track_caller]
fn wish(state: &mut GameState, seat: u8, player: u8, spell: &str) {
    let caster = Spellcaster::Entity(avatar(state, player));
    act(state, seat, Action::ChooseCaster { caster });
    act(state, 0, Action::ChooseRandomOutcome { outcome: card(spell).0 });
}

/// FAQ, Chaoswish: "When you cast "for free," you don't pay any additional costs."
#[test]
fn a_free_craterize_discards_no_site() {
    for hand in [vec![], vec![card("Valley")]] {
        // From hand, Craterize needs a site to discard.
        let mut paid = fated();
        paid.players[0].hand = [vec![card("Craterize")], hand.clone()].concat();
        let cast = Action::CastMagic { hand_idx: 0, caster_id: avatar(&paid, 0), target_sq: Some(12), target_unit: None };
        assert_eq!(offers(&paid, 0).contains(&cast), !hand.is_empty());

        let mut state = fated();
        state.players[0].hand = [vec![card("Chaoswish")], hand.clone()].concat();
        let caster_id = avatar(&state, 0);
        act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
        let mana = state.available_mana(0);
        wish(&mut state, 0, 0, "Craterize");
        let target = CastTarget::Magic { target_sq: Some(12), target_unit: None };
        act(&mut state, 0, Action::ChooseCast { declaration: CastDeclaration::New { origin: None, target } });
        assert!(state.sites[12].unwrap().is_rubble);
        // The destroyed site no longer gives its mana.
        assert_eq!(state.available_mana(0), mana - 1);
        assert_eq!(state.players[0].hand, hand);
        act(&mut state, 1, NO_COPY);
        assert!(!state.has_pending_response());
    }
}

/// FAQ, Chaoswish after Courtesan Thaïs: "It's still your turn, so your opponent still controls their own choices. They
/// can freely choose to copy Chaoswish or not."
#[test]
fn the_opponent_answers_for_themselves_on_the_turn_thais_is_cast() {
    for answer in [COPY, NO_COPY] {
        let mut state = fated();
        cast_minion(&mut state, "Courtesan Thaïs", at(7, Surface));
        cast_magic(&mut state, "Chaoswish", None, None);
        wish(&mut state, 0, 0, "Dodge Roll");
        assert_eq!(state.action_player(), 1);
        assert!(offers(&state, 0).is_empty());
        act(&mut state, 1, answer);
        if answer == COPY {
            wish(&mut state, 1, 1, "Dodge Roll");
            act(&mut state, 0, NO_COPY);
        }
        assert!(!state.has_pending_response());
    }
}

/// FAQ, Chaoswish after Courtesan Thaïs: "you can keep copying Chaoswish as long as you want; you will decide for yourself
/// and you will decide for them (since you're controlling their turn)."
#[test]
fn whoever_controls_the_turn_answers_for_both_players() {
    for thais in [true, false] {
        let mut state = fated();
        if thais { cast_minion(&mut state, "Courtesan Thaïs", at(7, Surface)); }
        act(&mut state, 0, Action::EndTurn);
        let seat = if thais { 0 } else { 1 };
        act(&mut state, seat, Action::DrawChoice { deck: DeckChoice::Spellbook });
        state.gain_mana(1, 20);
        hold(&mut state, 1, "Chaoswish");
        let caster_id = avatar(&state, 1);
        act(&mut state, seat, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
        wish(&mut state, seat, 1, "Dodge Roll");
        for player in [0, 1, 0, 1] {
            let seat = if player == 0 { 0 } else { seat };
            assert_eq!(state.action_player(), seat);
            assert!(offers(&state, 1 - seat).is_empty());
            act(&mut state, seat, COPY);
            wish(&mut state, seat, player, "Dodge Roll");
        }
        act(&mut state, 0, NO_COPY);
        assert!(!state.has_pending_response());
        assert_eq!((state.active_player, state.phase), (1, Phase::Main));
    }
}
