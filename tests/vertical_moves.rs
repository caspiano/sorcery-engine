//! Going below or coming up at the same site is a move (Codex, Move), whatever causes it.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

/// Player 0 controls a Valley on every square but the last. The Avatars stand in opposite corners.
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    (state.phase, state.turn) = (Phase::Main, 3);
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), u8::from(sq == 19), sq as u8));
    }
    for (player, sq) in [(0, 0), (1, 19)] {
        let avatar = state.players[player].avatar_unit_id;
        unit_mut(&mut state, avatar).sq = sq;
        state.players[player].hand.clear();
        state.gain_mana(player as u8, 20);
    }
    state
}

fn unit(state: &GameState, id: u16) -> Unit {
    state.units[state.unit_index(id).unwrap()]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

fn put(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, player, sq, region).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

fn actions(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, player: u8, action: Action) {
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new())
        .unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

fn pick(id: u16) -> Action {
    Action::ChooseEntity { entity_id: Some(id) }
}

fn exhume(state: &mut GameState, sq: u8) {
    state.players[0].hand.insert(0, card("Exhume"));
    let caster_id = state.players[0].avatar_unit_id;
    act(state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(sq), target_unit: None });
}

/// End the turn of player 0, whose Undertaker Engine at `sq` then moves `id` up or down.
fn engine_moves(state: &mut GameState, sq: u8, id: u16) {
    let engine = put(state, "Foot Soldier", 0, sq, Region::Surface);
    unit_mut(state, engine).card = card("Undertaker Engine");
    act(state, 0, Action::EndTurn);
    act(state, 0, pick(id));
}

#[test]
fn a_moss_troll_loses_stealth_when_an_effect_buries_it_or_brings_it_up() {
    let mut down = realm();
    let troll = put(&mut down, "Moss Troll", 0, 7, Region::Surface);
    unit_mut(&mut down, troll).stealth = true;
    engine_moves(&mut down, 7, troll);
    assert_eq!((unit(&down, troll).region, unit(&down, troll).stealth), (Region::Underground, false));

    let mut up = realm();
    let troll = put(&mut up, "Moss Troll", 0, 7, Region::Underground);
    unit_mut(&mut up, troll).stealth = true;
    exhume(&mut up, 7);
    assert_eq!((unit(&up, troll).region, unit(&up, troll).stealth), (Region::Surface, false));
}

#[test]
fn awakened_mummies_fight_an_enemy_that_an_effect_brings_up_above_them() {
    let mut state = realm();
    let mummies = put(&mut state, "Awakened Mummies", 0, 7, Region::Underground);
    let enemy = put(&mut state, "Field Laborers", 1, 7, Region::Underground);
    engine_moves(&mut state, 7, enemy);
    assert_eq!(unit(&state, mummies).region, Region::Surface);
    assert!(unit(&state, mummies).damage > 0, "they fight");
}

#[test]
fn a_pass_plug_serpent_answers_an_enemy_that_comes_up_nearby() {
    let mut state = realm();
    let serpent = put(&mut state, "Pass-plug Serpent", 0, 13, Region::Underground);
    put(&mut state, "Cave Trolls", 1, 12, Region::Underground);
    exhume(&mut state, 12);
    assert!(actions(&state, 0).contains(&pick(serpent)));
    act(&mut state, 0, pick(serpent));
    assert_eq!((unit(&state, serpent).sq, unit(&state, serpent).region), (12, Region::Surface));
    assert_eq!(state.units.iter().filter(|unit| unit.card == card("Skeleton")).count(), 2, "Exhume still finishes");
}

#[test]
fn a_pass_plug_serpent_answers_mummies_that_come_up_to_fight() {
    let mut state = realm();
    let serpent = put(&mut state, "Pass-plug Serpent", 0, 13, Region::Underground);
    let mummies = put(&mut state, "Awakened Mummies", 1, 12, Region::Underground);
    let bait = put(&mut state, "Foot Soldier", 0, 11, Region::Surface);
    act(&mut state, 0, Action::MoveUnit { unit_id: bait, dest: Loc { sq: 12, region: Region::Surface } });
    assert_eq!(unit(&state, mummies).region, Region::Surface);
    assert!(actions(&state, 0).contains(&pick(serpent)), "{:?}", actions(&state, 0));
}
