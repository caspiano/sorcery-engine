//! Codex examples and independent properties for movement, ongoing effects and combat.
use sorcery_engine::session::Player;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, create_game_in_format};
use sorcery_engine::grid::{Loc, Region::Surface};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};
mod connections;
mod control;
mod declarations;
mod depth_protection;
mod entry_rules;
mod movement_grants;
mod passives;
mod paths;
mod permissions;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card {name}"))
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Surface,
    }
}

fn site(state: &mut GameState, sq: u8, owner: u8, name: &str) {
    state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
}

/// Start in an ordinary main phase with all four affinities.
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 17, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20 {
        site(
            &mut state,
            sq,
            0,
            ["Valley", "Pond", "Wasteland", "Spire"][usize::from(sq % 4)],
        );
    }
    for (p, sq) in [(0, 2), (1, 17)] {
        state.players[p].hand.clear();
        let avatar = state.players[p].avatar_unit_id;
        unit_mut(&mut state, avatar).sq = sq;
        state.gain_mana(p as u8, 20);
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

fn put(state: &mut GameState, name: &str, player: u8, at: Loc) -> u16 {
    let id = summon_token_at(state, name, player, at.sq, at.region).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

fn artifact(state: &mut GameState, name: &str, player: u8, at: Loc, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner: player,
        controller: player,
        sq: at.sq,
        region: at.region,
        carried_by: bearer,
        tapped: false,
        facing: 0,
    });
    id
}

#[track_caller]
fn act(state: &mut GameState, player: u8, action: Action) {
    assert!(
        state.actions(Player::try_from(player).unwrap()).contains(&action),
        "missing {action:?}, offered {:?}",
        state.actions(Player::try_from(player).unwrap())
    );
    state.apply(Player::try_from(player).unwrap(), action).unwrap();
}

fn cast_aura(state: &mut GameState, name: &str, anchor_sq: u8) {
    state.players[0].hand = vec![card(name)];
    act(
        state,
        0,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq,
        },
    );
}

fn cast_on(state: &mut GameState, name: &str, target_unit: u16) {
    state.players[0].hand = vec![card(name)];
    let caster_id = state.players[0].avatar_unit_id;
    let action = state.actions(Player::P0).into_iter().find(|action| matches!(
        action, Action::CastMagic { hand_idx: 0, caster_id: id, target_unit: Some(target), .. }
            if *id == caster_id && *target == target_unit
    )).unwrap_or_else(|| panic!("cannot cast {name} on unit {target_unit}"));
    act(state, 0, action);
}

mod layers;

fn settle(state: &mut GameState) {
    sorcery_engine::engine::check_state_based_with::<false, _>(
        state,
        &sorcery_engine::StaticScriptRegistry::build(),
        &mut vec![],
    );
}

fn pass_turn(state: &mut GameState) {
    use sorcery_engine::engine::DeckChoice;
    let player = state.active_player;
    act(state, player, Action::EndTurn);
    act(
        state,
        1 - player,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
}

fn cast_spell(state: &mut GameState, name: &str) {
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand = vec![card(name)];
    act(
        state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
}

fn grapple(s: &mut GameState, unit_id: u16) {
    cast_spell(s, "Grapple Shot");
    act(s, 0, Action::ChooseUnit { unit_id });
}

mod oversized;

mod straddling;

mod words;

mod projectiles;

mod protection;

mod rules;

mod replacements;
