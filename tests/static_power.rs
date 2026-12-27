use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_without_hooks, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    for (owner, sq) in [(0, 1), (1, 19)] {
        let avatar = state.players[owner].avatar_unit_id;
        let slot = state.unit_index(avatar).unwrap();
        state.units[slot].sq = sq;
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn put(state: &mut GameState, name: &str, owner: u8, sq: u8, region: Region) -> u16 {
    summon_token_at(state, name, owner, sq, region).unwrap()
}

fn act(state: &mut GameState, action: Action) {
    assert!(
        expand_actions_with(state, 0, &NoopRegistry).contains(&action),
        "{action:?}"
    );
    apply_action_without_hooks(state, 0, action).unwrap();
}

fn equip(state: &mut GameState, name: &str, bearer: u16) -> u16 {
    state.players[0].hand = vec![card(name)];
    act(
        state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        },
    );
    state.artifacts.last().unwrap().id
}

fn assert_stats(state: &GameState, id: u16, expected: i16) {
    let unit = unit(state, id);
    assert_eq!(state.unit_attack(unit), expected, "{:?}", unit.card);
    assert_eq!(state.unit_defence(unit), expected, "{:?}", unit.card);
}

#[test]
fn pendragon_banner_depends_on_control_and_enemies_at_its_location() {
    let mut state = realm();
    let bearer = put(&mut state, "Foot Soldier", 0, 7, Region::Surface);
    let ally = put(&mut state, "Bosk Troll", 0, 8, Region::Surface);
    let distant_ally = put(&mut state, "Foot Soldier", 0, 14, Region::Surface);
    let nearby_enemy = put(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    put(&mut state, "Pit Vipers", 1, 7, Region::Underground);
    let artifact_id = equip(&mut state, "Pendragon Banner", bearer);
    assert_stats(&state, bearer, 2);
    assert_stats(&state, ally, 4);
    assert_stats(&state, distant_ally, 1);
    assert_stats(&state, nearby_enemy, 3);

    let enemy = put(&mut state, "Foot Soldier", 1, 7, Region::Surface);
    assert_stats(&state, bearer, 1);
    assert_stats(&state, ally, 3);
    let slot = state.unit_index(enemy).unwrap();
    state.remove_unit(slot);
    assert_stats(&state, ally, 4);
    act(
        &mut state,
        Action::Drop {
            unit_id: bearer,
            artifact_id,
        },
    );
    assert_stats(&state, ally, 3);
    act(
        &mut state,
        Action::PickUp {
            unit_id: bearer,
            artifact_id,
        },
    );
    assert_stats(&state, ally, 4);
}

#[test]
fn torch_and_pitchfork_uses_bearer_rarity_and_retains_grant_under_silence() {
    let mut state = realm();
    let bearer = put(&mut state, "Bosk Troll", 0, 7, Region::Surface);
    let ally = put(&mut state, "Foot Soldier", 0, 8, Region::Surface);
    let exceptional = put(&mut state, "Barging Barghest", 0, 7, Region::Surface);
    let enemy = put(&mut state, "Foot Soldier", 1, 8, Region::Surface);
    let artifact_id = equip(&mut state, "Torch and Pitchfork", bearer);
    assert_stats(&state, bearer, 4);
    assert_stats(&state, ally, 2);
    assert_stats(&state, exceptional, 3);
    assert_stats(&state, enemy, 1);

    let slot = state.unit_index(bearer).unwrap();
    state.units[slot].silenced = true;
    assert_stats(&state, ally, 2);
    state.units[slot].disabled = true;
    assert_stats(&state, ally, 1);
    state.units[slot].disabled = false;
    act(
        &mut state,
        Action::Drop {
            unit_id: bearer,
            artifact_id,
        },
    );
    act(
        &mut state,
        Action::PickUp {
            unit_id: exceptional,
            artifact_id,
        },
    );
    assert_stats(&state, ally, 1);
}

#[test]
fn desecrated_ground_strengthens_evil_units_at_both_levels_until_redeemed() {
    let mut state = realm();
    let surface = put(&mut state, "Barging Barghest", 0, 7, Region::Surface);
    let subsurface = put(&mut state, "Scourge Zombies", 1, 7, Region::Underground);
    let nearby = put(&mut state, "Barging Barghest", 0, 8, Region::Surface);
    let mortal = put(&mut state, "Foot Soldier", 1, 7, Region::Surface);
    state.sites[7] = Some(Site::played(card("Desecrated Ground"), 0, 7));
    assert_stats(&state, surface, 4);
    assert_stats(&state, subsurface, 3);
    assert_stats(&state, nearby, 3);
    assert_stats(&state, mortal, 1);

    let saint = put(&mut state, "Saint of Redemption", 1, 19, Region::Surface);
    assert_stats(&state, surface, 3);
    assert_stats(&state, subsurface, 2);
    let slot = state.unit_index(saint).unwrap();
    state.units[slot].silenced = true;
    assert_stats(&state, surface, 4);
    state.sites[7].as_mut().unwrap().silenced = true;
    assert_stats(&state, surface, 3);
    assert_stats(&state, subsurface, 2);
}
