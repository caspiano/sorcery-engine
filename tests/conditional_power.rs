use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_without_hooks, create_game_in_format};
use sorcery_engine::grid::{CardinalDirection, Loc, Region};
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
    state
}

fn put(state: &mut GameState, name: &str, owner: u8, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, owner, sq, region).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let slot = state.unit_index(id).unwrap();
    &mut state.units[slot]
}

fn assert_power(state: &GameState, id: u16, expected: i16) {
    let unit = unit(state, id);
    assert_eq!(state.unit_attack(unit), expected);
    assert_eq!(state.unit_defence(unit), expected);
}

fn offers(state: &GameState, action: Action) -> bool {
    expand_actions_with(state, 0, &NoopRegistry).contains(&action)
}

#[test]
fn a_tower_grants_spire_lich_live_power_ranged_and_spellcasting() {
    let mut state = realm();
    state.sites[0] = Some(Site::played(card("Gothic Tower"), 0, 0));
    let lich = put(&mut state, "Spire Lich", 0, 7, Region::Surface);
    let target = put(&mut state, "Bosk Troll", 1, 8, Region::Surface);
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id: lich,
        target_sq: Some(8),
        target_unit: Some(target),
    };
    let shot = Action::ShootRanged {
        unit_id: lich,
        direction: CardinalDirection::East,
    };
    state.players[0].hand = vec![card("Zap!")];
    assert_power(&state, lich, 1);
    assert!(!offers(&state, cast));
    assert!(!offers(&state, shot));

    for name in ["Lone Tower", "Spire", "Watchtower"] {
        state.sites[7] = Some(Site::played(card(name), 1, 7));
        assert_power(&state, lich, 3);
        assert!(
            state
                .unit_keywords(unit(&state, lich))
                .has(Keywords::SPELLCASTER)
        );
        assert!(offers(&state, cast));
        assert!(offers(&state, shot));
    }
    assert_power(&state, lich, 3);
    let mut armed = state.clone();
    apply_action_without_hooks(&mut armed, 0, shot).unwrap();
    assert!(
        armed.unit_index(target).is_none(),
        "Ranged strike uses the granted 3 power"
    );
    let mut casting = state.clone();
    apply_action_without_hooks(&mut casting, 0, cast).unwrap();
    assert_eq!(unit(&casting, target).damage, 1);

    state.sites[7].as_mut().unwrap().silenced = true;
    assert_power(&state, lich, 3);
    assert!(offers(&state, cast));
    unit_mut(&mut state, lich).silenced = true;
    assert_power(&state, lich, 1);
    let unchanged = format!("{state:?}");
    for action in [cast, shot] {
        assert!(!offers(&state, action));
        assert!(apply_action_without_hooks(&mut state, 0, action).is_err());
        assert_eq!(format!("{state:?}"), unchanged);
    }

    unit_mut(&mut state, lich).silenced = false;
    unit_mut(&mut state, lich).region = Region::Underground;
    assert_power(&state, lich, 1);
    assert!(
        !state
            .unit_keywords(unit(&state, lich))
            .has(Keywords::SPELLCASTER)
    );
    assert!(!offers(&state, shot));
}

#[test]
fn overbearing_bailiff_uses_its_controllers_back_row_and_royalty_in_its_region() {
    let mut state = realm();
    let bailiff = put(&mut state, "Overbearing Bailiff", 0, 1, Region::Surface);
    let opposing = put(&mut state, "Overbearing Bailiff", 1, 16, Region::Surface);
    assert_power(&state, bailiff, 7);
    assert_power(&state, opposing, 7);

    put(&mut state, "Crown Prince", 1, 1, Region::Underground);
    put(&mut state, "Kingswood Poachers", 1, 0, Region::Surface);
    assert_power(&state, bailiff, 7);
    let queen = put(&mut state, "The Faerie Queene", 1, 7, Region::Surface);
    assert_power(&state, bailiff, 0);
    unit_mut(&mut state, queen).silenced = true;
    assert_power(&state, bailiff, 0);
    state.remove_unit(state.unit_index(queen).unwrap());
    assert_power(&state, bailiff, 7);
    let advance = Action::MoveUnit {
        unit_id: bailiff,
        dest: Loc {
            sq: 6,
            region: Region::Surface,
        },
    };
    assert!(offers(&state, advance));
    apply_action_without_hooks(&mut state, 0, advance).unwrap();
    assert_power(&state, bailiff, 0);
    assert_power(&state, opposing, 7);
}

#[test]
fn vanguard_knights_lose_the_bonus_at_equal_or_further_rows_of_allies() {
    let mut state = realm();
    let knights = put(&mut state, "Vanguard Knights", 0, 12, Region::Surface);
    let opposing = put(&mut state, "Vanguard Knights", 1, 6, Region::Surface);
    let enemy = put(&mut state, "Foot Soldier", 1, 18, Region::Surface);
    assert_power(&state, knights, 4);
    assert_power(&state, opposing, 4);

    let equal = put(&mut state, "Vanguard Knights", 0, 11, Region::Surface);
    assert_power(&state, knights, 2);
    assert_power(&state, equal, 2);
    state.remove_unit(state.unit_index(equal).unwrap());
    assert_power(&state, knights, 4);

    let beyond = put(&mut state, "Cave Trolls", 0, 16, Region::Underground);
    assert_power(&state, knights, 2);
    state.remove_unit(state.unit_index(beyond).unwrap());
    assert_power(&state, knights, 4);

    // Even your Avatar breaks the tie, while enemy units do not compete.
    let avatar = state.players[0].avatar_unit_id;
    unit_mut(&mut state, avatar).sq = 13;
    assert_power(&state, knights, 2);
    unit_mut(&mut state, enemy).sq = 1;
    assert_power(&state, opposing, 2);
}
