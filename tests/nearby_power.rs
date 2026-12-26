use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{
    query::{View, validate_world},
};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let deck = |name| DeckSpec {
        collection: vec![],
        avatar: card(name),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(avatar), deck("Sorcerer")],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = if sq < 10 { "Valley" } else { "Wasteland" };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn stats(state: &GameState, id: u16) -> (i16, i16) {
    (
        state.unit_attack(unit(state, id)),
        state.unit_defence(unit(state, id)),
    )
}

fn summon(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    summon_token_at(state, name, player, sq, region).unwrap()
}

#[track_caller]
fn act(state: &mut GameState, action: Action, registry: &StaticScriptRegistry) {
    assert!(
        expand_actions_with(state, 0, registry).contains(&action),
        "{action:?}"
    );
    apply_action_with::<false, _>(state, 0, action, registry, &mut vec![]).unwrap();
    assert!(validate_world(View::new(state)).is_ok());
}

fn cast(state: &mut GameState, name: &str, sq: u8, registry: &StaticScriptRegistry) -> u16 {
    let hand_idx = u8::try_from(state.players[0].hand.len()).unwrap();
    state.players[0].hand.push(card(name));
    act(
        state,
        Action::CastMinion {
            hand_idx,
            sq,
            region: Region::Surface,
        },
        registry,
    );
    state
        .units
        .iter()
        .filter(|unit| unit.card == card(name))
        .map(|unit| unit.id)
        .max()
        .unwrap()
}

fn move_source(state: &mut GameState, id: u16, sq: u8, registry: &StaticScriptRegistry) {
    let source = state.unit_index(id).unwrap();
    state.units[source].entered_turn = 1;
    act(
        state,
        Action::MoveUnit {
            unit_id: id,
            dest: Loc {
                sq,
                region: Region::Surface,
            },
        },
        registry,
    );
}

#[test]
fn death_knights_stack_for_other_allied_undead_and_resettle_after_leaving_range() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let ally = summon(&mut state, "Barrow Wight", 0, 12, Region::Surface);
    let enemy = summon(&mut state, "Barrow Wight", 1, 12, Region::Surface);
    let below = summon(&mut state, "Barrow Wight", 0, 12, Region::Underground);
    let first = cast(&mut state, "Death Knight", 6, &registry);
    assert_eq!(stats(&state, first), (3, 3));
    assert_eq!(stats(&state, ally), (3, 3));
    assert_eq!(stats(&state, enemy), (2, 2));
    assert_eq!(stats(&state, below), (2, 2));

    let second = cast(&mut state, "Death Knight", 7, &registry);
    assert_eq!(stats(&state, first), (4, 4));
    assert_eq!(stats(&state, second), (4, 4));
    assert_eq!(stats(&state, ally), (4, 4));

    let wounded = state.unit_index(ally).unwrap();
    state.units[wounded].damage = 2;
    move_source(&mut state, first, 1, &registry);
    assert_eq!(stats(&state, ally), (3, 3));
    move_source(&mut state, second, 2, &registry);
    assert!(state.unit_index(ally).is_none());
    assert!(state.players[0].cemetery.contains(&card("Barrow Wight")));
}

#[test]
fn fallen_angel_counts_effective_allied_demons_including_itself_under_corruptor() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Corruptor");
    let ally = summon(&mut state, "Hellhounds", 0, 12, Region::Surface);
    let enemy = summon(&mut state, "Hellhounds", 1, 12, Region::Surface);
    let angel = summon(&mut state, "Malakhim", 0, 12, Region::Surface);

    let source = cast(&mut state, "Fallen Angel", 6, &registry);
    assert!(
        state
            .unit_keywords(unit(&state, source))
            .has(Keywords::AIRBORNE)
    );
    assert_eq!(stats(&state, source), (4, 4));
    assert_eq!(stats(&state, ally), (4, 4));
    assert_eq!(stats(&state, enemy), (3, 3));
    assert_eq!(stats(&state, angel), (5, 5));

    let slot = state.unit_index(source).unwrap();
    state.units[slot].disabled = true;
    assert!(
        !state
            .unit_keywords(unit(&state, source))
            .has(Keywords::AIRBORNE)
    );
    assert_eq!(stats(&state, source), (3, 3));
    assert_eq!(stats(&state, ally), (3, 3));
    assert_eq!(stats(&state, angel), (4, 4));
}

#[test]
fn mayor_buffs_mortals_on_both_sides_except_itself_and_protected_cards() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let ally = summon(&mut state, "Field Laborers", 0, 12, Region::Surface);
    let enemy = summon(&mut state, "Field Laborers", 1, 12, Region::Surface);
    let protected = summon(&mut state, "Monks of Kobalsa", 0, 12, Region::Surface);
    let non_mortal = summon(&mut state, "Hellhounds", 1, 12, Region::Surface);

    let source = cast(&mut state, "Mayor of Milborne", 6, &registry);
    assert_eq!(stats(&state, source), (2, 2));
    assert_eq!(stats(&state, ally), (3, 3));
    assert_eq!(stats(&state, enemy), (3, 3));
    assert_eq!(stats(&state, protected), (4, 4));
    assert_eq!(stats(&state, non_mortal), (3, 3));

    move_source(&mut state, source, 1, &registry);
    assert_eq!(stats(&state, ally), (2, 2));
    assert_eq!(stats(&state, enemy), (2, 2));
}

#[test]
fn grey_wolves_and_moonsong_share_the_pack_name_while_nearby() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    state.sites[2] = Some(Site::played(card("Spire"), 0, 2));
    let rival = summon(&mut state, "Grey Wolves", 1, 12, Region::Surface);
    let far = summon(&mut state, "Grey Wolves", 0, 19, Region::Surface);
    let wolf = cast(&mut state, "Grey Wolves", 6, &registry);
    assert_eq!(stats(&state, wolf), (2, 2));
    let moonsong = cast(&mut state, "Moonsong Talagelum", 7, &registry);
    assert_eq!(unit(&state, moonsong).card, card("Moonsong Talagelum"));
    assert!(
        state
            .unit_keywords(unit(&state, moonsong))
            .has(Keywords::AIRBORNE)
    );
    assert_eq!(stats(&state, wolf), (3, 3));
    assert_eq!(stats(&state, rival), (3, 3));
    assert_eq!(stats(&state, moonsong), (5, 5));
    assert_eq!(stats(&state, far), (1, 1));

    let mut silenced = state.clone();
    let slot = silenced.unit_index(wolf).unwrap();
    silenced.units[slot].silenced = true;
    assert_eq!(stats(&silenced, wolf), (1, 1));
    assert_eq!(stats(&silenced, moonsong), (5, 5));
    let slot = silenced.unit_index(moonsong).unwrap();
    silenced.units[slot].silenced = true;
    assert_eq!(stats(&silenced, rival), (2, 2));

    move_source(&mut state, moonsong, 3, &registry);
    assert_eq!(stats(&state, wolf), (2, 2));
    assert_eq!(stats(&state, moonsong), (3, 3));
}

#[test]
fn relentless_crowd_counts_adjacent_crowds_on_both_sides_but_not_wolves() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let other = summon(&mut state, "Relentless Crowd", 1, 7, Region::Surface);
    summon(&mut state, "Grey Wolves", 0, 6, Region::Surface);
    let crowd = cast(&mut state, "Relentless Crowd", 6, &registry);
    let base = i16::from(card("Relentless Crowd").def().attack.unwrap());
    assert_eq!(stats(&state, crowd), (base + 1, base + 1));
    assert_eq!(stats(&state, other), (base + 1, base + 1));
    move_source(&mut state, crowd, 5, &registry);
    assert_eq!(stats(&state, crowd), (base, base));
    assert_eq!(stats(&state, other), (base, base));
}

#[test]
fn search_party_counts_its_cemetery_as_a_casualty_reaches_it() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    for sq in [0, 1] {
        state.sites[sq] = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    state.players[1].cemetery.push(card("Search Party"));
    state.players[0].cemetery.push(card("Grey Wolves"));
    let survivor = cast(&mut state, "Search Party", 6, &registry);
    let casualty = cast(&mut state, "Search Party", 7, &registry);
    assert_eq!(stats(&state, survivor), (3, 3));
    assert_eq!(stats(&state, casualty), (3, 3));
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Arc Lightning"));
    act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(7),
            target_unit: Some(casualty),
        },
        &registry,
    );
    assert!(state.unit_index(casualty).is_none());
    assert!(state.players[0].cemetery.contains(&card("Search Party")));
    assert_eq!(stats(&state, survivor), (4, 4));
}
