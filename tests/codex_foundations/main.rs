//! Properties for Codex entries from Abilities through Cost. Expected results
//! use the printed rules and small board models independent of legal actions.
use sorcery_engine::session::Player;
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, Activation, DeckSpec, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use std::sync::LazyLock;

mod abilities;
mod attack;
mod borrowed;
mod cargo;
mod casting;
mod characteristics;
mod nontargeted;
mod placement;
mod rest;
mod travel;
mod triggers;

static REGISTRY: LazyLock<StaticScriptRegistry> = LazyLock::new(StaticScriptRegistry::build);

fn card(name: &str) -> CardId {
    card_by_name(name).expect(name)
}

fn realm(active: u8) -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Bosk Troll"); 30],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20u8 {
        let name = ["Valley", "Spire", "Arid Desert", "Stream"][usize::from(sq % 4)];
        state.sites[usize::from(sq)] = Some(Site::played(card(name), active, sq));
    }
    for (player, sq) in [(0, 2), (1, 17)] {
        let id = state.players[usize::from(player)].avatar_unit_id;
        unit_mut(&mut state, id).sq = sq;
        state.players[usize::from(player)].hand.clear();
        state.gain_mana(player, 20);
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).expect("unit in play")]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let slot = state.unit_index(id).expect("unit in play");
    &mut state.units[slot]
}

fn put(state: &mut GameState, name: &str, seat: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, seat, sq, Region::Surface).expect(name);
    unit_mut(state, id).entered_turn = state.turn - 1;
    id
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn offers(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &*REGISTRY)
}

#[track_caller]
fn play(state: &mut GameState, action: Action) {
    let player = state.action_player();
    let actions = offers(state, player);
    assert!(
        actions.contains(&action),
        "player {player} missing {action:?} in {actions:?}"
    );
    state.apply(Player::try_from(player).unwrap(), action).unwrap();
}

#[track_caller]
fn refused(state: &GameState, player: u8, action: Action) {
    assert!(
        !offers(state, player).contains(&action),
        "player {player} offered {action:?}"
    );
    let mut branch = state.clone();
    assert!(
        branch.apply(Player::try_from(player).unwrap(), action).is_err(),
        "player {player} played {action:?}"
    );
    assert_eq!(
        format!("{branch:?}"),
        format!("{state:?}"),
        "rejection mutated the game"
    );
}
