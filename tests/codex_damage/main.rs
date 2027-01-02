//! Checks of Codex entries from Damage through Move.
//! Expected results use the rule's arithmetic or a small board, independent of engine helpers.

use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, check_state_based_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use std::sync::LazyLock;

mod acting;
mod arrival;
mod combat;
mod credit;
mod damage;
mod disabled;
mod flight;
mod free;
mod interaction;
mod interruptions;
mod keywords;
mod life;
mod order;
mod replacements;
mod targeting;
mod terrain;
mod zones;

static CARDS: LazyLock<StaticScriptRegistry> = LazyLock::new(StaticScriptRegistry::build);

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("missing card {name}"))
}

fn realm(active: u8) -> GameState {
    realm_with_avatar(active, "Sorcerer")
}

fn realm_with_avatar(active: u8, avatar: &str) -> GameState {
    let deck = || DeckSpec {
        avatar: card(avatar),
        atlas: vec![card("Valley"); 10],
        spellbook: vec![card("Bosk Troll"); 10],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20u8 {
        state.sites[sq as usize] = Some(Site::played(card("Valley"), u8::from(sq >= 10), sq));
    }
    for (seat, sq) in [(0, 0), (1, 19)] {
        state.players[seat].hand.clear();
        let id = state.players[seat].avatar_unit_id;
        get_mut(&mut state, id).sq = sq;
    }
    state
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn minion(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    get_mut(state, id).entered_turn = 1;
    id
}

fn get(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn get_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let slot = state.unit_index(id).unwrap();
    &mut state.units[slot]
}

fn choices(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &*CARDS)
}

#[track_caller]
fn act(state: &mut GameState, player: u8, action: Action) {
    let legal = choices(state, player);
    assert!(
        legal.contains(&action),
        "player {player} missing {action:?} from {legal:?}"
    );
    apply_action_with::<false, _>(state, player, action, &*CARDS, &mut vec![]).unwrap();
}

fn settle(state: &mut GameState) {
    check_state_based_with::<false, _>(state, &*CARDS, &mut vec![]);
}

#[track_caller]
fn cast_unbound(s: &mut GameState, name: &str) {
    let player = s.active_player;
    let seat = &mut s.players[player as usize];
    let caster_id = seat.avatar_unit_id;
    seat.hand = vec![card(name)];
    s.gain_mana(player, 5);
    act(
        s,
        player,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
}
