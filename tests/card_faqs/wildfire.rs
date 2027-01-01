//! Official FAQs for Wildfire.
use crate::support::*;
use sorcery_engine::actions::CastTarget;

/// A Wildfire can burn only 6 and 7, with voids around them. Player 0's Avatar is on 0 and a wizard on 13, near one each.
fn two_sites() -> (GameState, u16) {
    let mut state = realm();
    void(&mut state, &[1, 2, 5, 8, 11, 12]);
    let me = avatar(&state, 0);
    unit_mut(&mut state, me).sq = 0;
    let wizard = put(&mut state, "Apprentice Wizard", 0, at(13, Surface));
    (state, wizard)
}

/// End the turn, take the only step each Wildfire has, and give the squares that burn then.
fn burn(state: &mut GameState) -> Vec<u32> {
    let player = state.active_player;
    act(state, player, Action::EndTurn);
    while state.active_player == player {
        let chooser = state.action_player();
        let next = offers(state, chooser)[0];
        act(state, chooser, next);
    }
    act(state, 1 - player, Action::DrawChoice { deck: DeckChoice::Spellbook });
    state.auras.iter().map(|aura| aura.sq_mask.trailing_zeros()).collect()
}

/// FAQ, Wildfire: "Once it leaves play, a Wildfire forgets all the places it visited."
#[test]
fn a_later_wildfire_may_visit_the_same_places() {
    let (mut state, _) = two_sites();
    for cast in 1..=2 {
        cast_aura(&mut state, "Wildfire", 6);
        assert_eq!(burn(&mut state), [7], "cast {cast}");
        assert_eq!(burn(&mut state), [0; 0], "cast {cast}: it has been everywhere, so it is dispelled");
        assert_eq!(state.players[0].cemetery.as_slice(), vec![card("Wildfire"); cast]);
    }
}

/// FAQ, Wildfire: "If you have multiple Wildfires in play, track them each separately."
#[test]
fn two_wildfires_remember_their_own_places() {
    let (mut state, caster_id) = two_sites();
    cast_aura(&mut state, "Wildfire", 6);
    hold(&mut state, 0, "Wildfire");
    act(&mut state, 0, Action::CastSpell { source: CastSource::Hand(0), caster_id, target: CastTarget::Aura { anchor_sq: 7 } });
    assert_eq!(burn(&mut state), [7, 6], "each goes where the other has been");
    assert_eq!(burn(&mut state), [0; 0]);
}
