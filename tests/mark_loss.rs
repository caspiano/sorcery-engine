use sorcery_engine::engine::Activation;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, check_state_based, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let deck = |name| DeckSpec {
        avatar: card(name),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(avatar), deck("Sorcerer")],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let owner = u8::from(sq >= 15);
        let name = if matches!(sq, 0 | 1 | 15 | 16) {
            "Spire"
        } else {
            "Valley"
        };
        *site = Some(Site::played(card(name), owner, sq as u8));
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let slot = state.unit_index(id).unwrap();
    &mut state.units[slot]
}

fn put(state: &mut GameState, name: &str, owner: u8, sq: u8, region: Region) -> u16 {
    summon_token_at(state, name, owner, sq, region).unwrap()
}

fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    let registry = StaticScriptRegistry::build();
    assert!(
        expand_actions_with(state, player, &registry).contains(&action),
        "{action:?}"
    );
    apply_action_with::<false, _>(state, player, action, &registry, &mut Vec::new()).unwrap();
}

fn cast_minion(state: &mut GameState, name: &str, sq: u8) -> u16 {
    let card = card(name);
    state.players[0].hand = vec![card];
    act(
        state,
        Action::CastMinion {
            hand_idx: 0,
            sq,
            region: Region::Surface,
        },
    );
    state
        .units
        .iter()
        .find(|unit| unit.card == card)
        .unwrap()
        .id
}

#[test]
fn hunting_party_only_removes_enemy_marks_in_its_nearby_region() {
    let mut state = realm("Sorcerer");
    let near = put(&mut state, "Moss Troll", 1, 8, Region::Surface);
    let underground = put(&mut state, "Cave Trolls", 1, 7, Region::Underground);
    unit_mut(&mut state, underground).stealth = true;
    let far = put(&mut state, "Moss Troll", 1, 19, Region::Surface);
    let ally = put(&mut state, "Moss Troll", 0, 6, Region::Surface);
    assert!(
        [near, underground, far, ally]
            .iter()
            .all(|&id| unit(&state, id).stealth)
    );
    let party = cast_minion(&mut state, "Hunting Party", 7);
    assert!(!unit(&state, near).stealth);
    assert!(
        [underground, far, ally]
            .iter()
            .all(|&id| unit(&state, id).stealth)
    );

    unit_mut(&mut state, party).disabled = true;
    let new = put(&mut state, "Moss Troll", 1, 7, Region::Surface);
    assert!(unit(&state, new).stealth);
    unit_mut(&mut state, party).disabled = false;
    check_state_based(&mut state);
    assert!(!unit(&state, new).stealth);
}

#[test]
fn master_tracker_and_sir_bors_strip_enemy_marks_realm_wide_until_removed() {
    for name in ["Master Tracker", "Sir Bors the Younger"] {
        let mut state = realm("Sorcerer");
        let far = put(&mut state, "Moss Troll", 1, 19, Region::Surface);
        let underground = put(&mut state, "Cave Trolls", 1, 13, Region::Underground);
        unit_mut(&mut state, underground).stealth = true;
        let ally = put(&mut state, "Moss Troll", 0, 6, Region::Surface);
        let source = cast_minion(&mut state, name, 7);
        assert!(!unit(&state, far).stealth);
        assert!(!unit(&state, underground).stealth);
        assert!(unit(&state, ally).stealth);

        state.active_player = 1;
        state.gain_mana(1, 1);
        let vanish = Action::CastMagic {
            hand_idx: 0,
            caster_id: state.players[1].avatar_unit_id,
            target_sq: None,
            target_unit: None,
        };
        state.players[1].hand = vec![card("Vanishment")];
        state.players[1].spellbook.extend([card("Zap!"); 2]);
        act(&mut state, vanish);
        assert!(!unit(&state, far).stealth);
        assert!(!unit(&state, underground).stealth);

        state.remove_unit(state.unit_index(source).unwrap());
        assert!(!unit(&state, far).stealth);
        state.players[1].hand = vec![card("Vanishment")];
        act(&mut state, vanish);
        assert!(unit(&state, far).stealth);
        assert!(unit(&state, underground).stealth);
    }
}

#[test]
fn the_order_removes_ward_from_nearby_sites_and_units_before_ward_power() {
    let mut state = realm("Savior");
    let angel = put(&mut state, "Angel Ascendant", 0, 6, Region::Surface);
    let enemy = put(&mut state, "Bosk Troll", 1, 8, Region::Surface);
    let underground = put(&mut state, "Cave Trolls", 1, 7, Region::Underground);
    let faith = put(&mut state, "Faith Incarnate", 0, 13, Region::Surface);
    for id in [angel, enemy, underground] {
        unit_mut(&mut state, id).ward = true;
    }
    for (sq, owner) in [(6, 0), (8, 1), (19, 1)] {
        let mut site = Site::played(card("Valley"), owner, sq);
        site.ward = true;
        state.sites[usize::from(sq)] = Some(site);
    }
    assert_eq!(state.unit_attack(unit(&state, faith)), 12);
    assert_eq!(state.unit_attack(unit(&state, angel)), 3);
    let order = cast_minion(&mut state, "Order of the Pale Worm", 7);
    assert!(!unit(&state, angel).ward);
    assert!(!unit(&state, enemy).ward);
    assert!(unit(&state, underground).ward);
    assert!(!state.sites[6].unwrap().ward && !state.sites[8].unwrap().ward);
    assert!(state.sites[19].unwrap().ward);
    assert_eq!(state.unit_attack(unit(&state, faith)), 4);
    assert_eq!(state.unit_attack(unit(&state, angel)), 2);
    assert!(
        !state
            .unit_keywords(unit(&state, angel))
            .has(Keywords::AIRBORNE)
    );

    let ward = Action::ActivateAbility {
        source_id: state.players[0].avatar_unit_id,
        ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(angel) },
    };
    act(&mut state, ward);
    assert!(!unit(&state, angel).ward);
    unit_mut(&mut state, order).silenced = true;
    check_state_based(&mut state);
    assert!(
        !unit(&state, angel).ward,
        "losing the suppressor does not recreate a mark"
    );
    act(&mut state, ward);
    assert!(unit(&state, angel).ward);
    assert_eq!(state.unit_attack(unit(&state, faith)), 6);
}
