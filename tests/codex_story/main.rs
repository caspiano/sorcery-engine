//! Properties of Search through Zone from the publisher's Codex.
//! Use the same action, observation and settlement paths as an ordinary game.
use sorcery_engine::session::Player;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, Picks, create_game_with_first};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameState, Phase, Site, Unit};

mod activated;
mod competing;
mod depth;
mod examples;
mod setup;
mod sites;
mod steps;
mod story;
mod summoning;
mod terrain;
mod timing;
mod tournament;
mod transform;
mod turns;
mod units;
mod updated;
mod ward;
mod water;
mod zones;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card {name}"))
}

fn deck(avatar: &str) -> DeckSpec {
    DeckSpec {
        avatar: card(avatar),
        atlas: vec![card("Valley"); 12],
        spellbook: vec![card("Bosk Troll"); 24],
        collection: vec![],
    }
}

fn realm() -> GameState {
    realm_with_avatar("Elementalist")
}

fn realm_with_avatar(avatar: &str) -> GameState {
    let mut state = create_game_with_first([deck(avatar), deck("Sorcerer")], 17, 0);
    state.turn = 3;
    state.phase = Phase::Main;
    for player in &mut state.players {
        player.hand.clear();
    }
    for sq in 0..20 {
        let name = ["Valley", "Spire", "Wasteland", "Stream"][usize::from(sq % 4)];
        site(&mut state, name, 0, sq);
    }
    state.gain_mana(0, 20);
    state
}

fn site(state: &mut GameState, name: &str, controller: u8, sq: u8) {
    let mut site = Site::played(card(name), controller, sq);
    site.entered_at = u32::from(sq) + 1;
    state.sites[usize::from(sq)] = Some(site);
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).expect("unit in realm")]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).expect("unit in realm");
    &mut state.units[index]
}

fn veteran(state: &mut GameState, name: &str, controller: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, controller, sq, Region::Surface).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn step(unit_id: u16, sq: u8) -> Action {
    Action::MoveUnit {
        unit_id,
        dest: surface(sq),
    }
}

/// Straight to the next square, even if something there makes the route a choice.
#[track_caller]
fn walk(state: &mut GameState, unit_id: u16, sq: u8) {
    let straight = |action: &Action| match *action {
        Action::MoveByPath { unit_id: id, path, attack: None } => id == unit_id && path.steps().eq([surface(sq)]),
        _ => *action == step(unit_id, sq),
    };
    let seat = Player::try_from(unit(state, unit_id).controller).unwrap();
    let action = state.actions(seat).into_iter().find(straight).expect("a way to the next square");
    play(state, action);
}

#[track_caller]
fn play(state: &mut GameState, action: Action) {
    let player = state.action_player();
    let offers = state.actions(Player::try_from(player).unwrap());
    assert!(
        offers.contains(&action),
        "missing {action:?} for seat {player}"
    );
    state.apply(Player::try_from(player).unwrap(), action).unwrap();
}

fn cast(state: &mut GameState, name: &str, target_sq: Option<u8>, target_unit: Option<u16>) {
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.insert(0, card(name));
    play(
        state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq,
            target_unit,
        },
    );
}

fn avatar_mut(state: &mut GameState, player: usize) -> &mut Unit {
    unit_mut(state, state.players[player].avatar_unit_id)
}
