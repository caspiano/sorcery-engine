//! The rules set no limit on how much the realm can hold.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Border, CardinalDirection::North, Loc, Region};
use sorcery_engine::state::{Aura, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state = create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Arid Desert"), 0, sq as u8));
    }
    state.gain_mana(0, 100);
    state
}

fn offers(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, state.action_player(), &StaticScriptRegistry::build())
}

#[track_caller]
fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut vec![])
        .unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

#[test]
fn a_player_can_keep_casting_auras() {
    let mut state = realm();
    for count in 1..=20 {
        state.players[0].hand = vec![card("Wall of Fire")];
        let cast = offers(&state)
            .into_iter()
            .find(|action| matches!(action, Action::CastBorderAura { .. }))
            .unwrap_or_else(|| panic!("aura {count} can't be cast"));
        act(&mut state, cast);
        assert_eq!(state.auras.len(), count);
    }
}

/// Damage dealt to a minion that crosses one border with this many walls on it.
fn damage_from_walls(count: usize) -> i16 {
    let mut state = realm();
    for _ in 0..count {
        state.players[0].hand = vec![card("Wall of Fire")];
        act(&mut state, Action::CastBorderAura { hand_idx: 0, border: Border { square: 6, direction: North } });
    }
    let id = summon_token_at(&mut state, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    state.units[slot].power_mod = 100;
    // Square 11 is north of square 6.
    act(&mut state, Action::MoveUnit { unit_id: id, dest: Loc { sq: 11, region: Region::Surface } });
    while state.has_pending_response() {
        let next = offers(&state)[0];
        act(&mut state, next);
    }
    state.units[state.unit_index(id).unwrap()].damage
}

#[test]
fn every_wall_on_a_border_damages_a_minion_that_crosses_it() {
    let one = damage_from_walls(1);
    assert!(one > 0);
    assert_eq!(damage_from_walls(12), 12 * one);
}

#[test]
fn a_crowded_realm_offers_every_aura() {
    let mut state = realm();
    for _ in 0..30 {
        let id = state.alloc_id();
        state.auras.push(Aura {
            animation: None, copied_from: None, mesmerism: None, owner: 0, id, card: card("Sandstorm"),
            controller: 0, sq_mask: 0b11_00011, entered_turn: 1,
            entered_at: 1, border: None,
        });
    }
    state.players[0].hand = vec![card("Sandstorm")];
    let cast = offers(&state).into_iter().find(|action| matches!(action, Action::CastAura { .. })).expect("another aura");
    act(&mut state, cast);
    assert_eq!(state.auras.len(), 31);
}
