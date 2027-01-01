//! Official FAQs for Clamor of Harpies, shared with Guardian Angel, Harpyon Urge and Lacuna Entity.
use crate::support::*;

/// An Aura on the 2x2 squares from `anchor`.
fn aura(state: &mut GameState, name: &str, player: u8, anchor: u8) {
    let id = state.alloc_id();
    state.auras.push(Aura {
        id, card: card(name), owner: player, controller: player, sq_mask: 0b1100011 << anchor, entered_turn: 1, entered_at: 1,
        border: None, mesmerism: None, animation: None, copied_from: None,
    });
}

fn power(state: &GameState, id: u16) -> i16 {
    state.unit_power(unit(state, id))
}

/// FAQ, Clamor of Harpies: "Once the effect is resolving and minions are moving, it does not matter if the relative powers
/// change after that point."
#[test]
fn a_minion_that_grows_as_it_arrives_is_still_struck() {
    let mut state = realm();
    aura(&mut state, "Crusade", 1, 6);
    let boars = put(&mut state, "Wild Boars", 1, at(18, Surface));
    let harpies = cast_minion(&mut state, "Clamor of Harpies", at(6, Surface));
    let target = |strike: bool| Action::ChooseGenesisTarget { id: Some(boars), at: strike.then_some(at(6, Surface)) };
    let mut spared = state.clone();
    act(&mut spared, 0, target(false));
    assert_eq!((unit(&spared, boars).sq, power(&spared, boars), power(&spared, harpies)), (6, 3, 3));
    act(&mut state, 0, target(true));
    assert!(!alive(&state, boars));
}

/// FAQ, Lacuna Entity: the same answer.
#[test]
fn a_minion_that_grows_as_it_arrives_is_still_dragged_in() {
    let mut state = realm();
    aura(&mut state, "Crusade", 1, 5);
    let troll = put(&mut state, "Bosk Troll", 1, at(7, Surface));
    let lacuna = cast_minion(&mut state, "Lacuna Entity", at(6, Surface));
    if state.has_pending_response() { act(&mut state, 0, Action::ChooseGenesisTarget { id: Some(troll), at: None }); }
    assert_eq!((unit(&state, troll).sq, power(&state, troll), power(&state, lacuna)), (6, 4, 4));
}

/// FAQ, Harpyon Urge: the same answer. The ally is stronger only until it leaves the Crusade.
#[test]
fn an_ally_that_shrinks_as_it_flies_still_strikes() {
    for crusade in [true, false] {
        let mut state = realm();
        if crusade { aura(&mut state, "Crusade", 0, 0); }
        let ally = put(&mut state, "Bosk Troll", 0, at(6, Surface));
        let target = put(&mut state, "Cave Trolls", 1, at(12, Surface));
        cast_magic(&mut state, "Harpyon Urge", None, None);
        while state.has_pending_response() {
            act_on(&mut state, 0, |action| matches!(action, Action::ChooseUnit { .. }));
        }
        assert_eq!((unit(&state, ally).sq, power(&state, ally)), (if crusade { 12 } else { 6 }, 3));
        assert_eq!(alive(&state, target), !crusade, "without the Crusade they are equal, so nobody flies");
    }
}

/// FAQ, Guardian Angel: the same answer. She is stronger only until she leaves the Crusade.
#[test]
fn an_angel_that_shrinks_as_it_flies_still_wards() {
    for crusade in [true, false] {
        let mut state = realm();
        if crusade { aura(&mut state, "Crusade", 0, 0); }
        let ally = put(&mut state, "Bosk Troll", 0, at(12, Surface));
        let angel = cast_minion(&mut state, "Guardian Angel", at(6, Surface));
        assert!(!state.has_pending_response());
        assert_eq!((unit(&state, angel).sq, power(&state, angel)), (if crusade { 12 } else { 6 }, 3));
        assert_eq!(unit(&state, ally).ward, crusade);
    }
}

/// FAQ, Clamor of Harpies: "Only check that the target is weaker when it is initially targeted, and when the effect first
/// starts to resolve from the storyline."
#[test]
fn a_target_that_grows_before_the_effect_starts_to_resolve_is_left_alone() {
    for hyena_first in [true, false] {
        let mut state = realm();
        // Golden Dawn deals both minions at once. The Hyena gains +2 power if it banishes a Demon.
        state.players[0].spellbook = ["Redmane Hyena", "Clamor of Harpies"].map(card).into_iter().collect();
        state.players[1].cemetery = [card("Hellhounds")].into_iter().collect();
        cast_magic(&mut state, "Golden Dawn", None, None);
        for sq in [0, 4] { act(&mut state, 0, Action::ChooseSquare { sq: Some(sq) }); }
        let [harpies, hyena] = ["Clamor of Harpies", "Redmane Hyena"].map(|name| named(&state, name));
        act(&mut state, 0, Action::OrderPassiveEntry { unit_id: harpies });
        act(&mut state, 0, Action::OrderGenesis { unit_id: if hyena_first { hyena } else { harpies } });
        act(&mut state, 0, Action::ChooseGenesisTarget { id: Some(hyena), at: None });
        if !hyena_first { assert_eq!((unit(&state, hyena).sq, power(&state, hyena)), (0, 2)); }
        act(&mut state, 0, Action::ChooseCemeteryCard { card: Some(CemeteryCard { owner: 1, index: 0 }) });
        assert!(!state.has_pending_response());
        assert_eq!((unit(&state, hyena).sq, power(&state, hyena)), (if hyena_first { 4 } else { 0 }, 4));
    }
}
