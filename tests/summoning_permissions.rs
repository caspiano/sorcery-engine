use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::{Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_with_first};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn realm(card: &str) -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: Vec::new(),
        atlas: Vec::new(),
    };
    let mut state = create_game_with_first([deck(), deck()], 17, 0);
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0].hand.push(card_by_name(card).unwrap());
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state
}

fn apply(state: &mut GameState, player: u8, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new())
}

#[test]
fn lugbog_cat_can_and_must_be_cast_to_a_water_site() {
    let mut state = realm("Lugbog Cat");
    let stream = card_by_name("Stream").unwrap();
    for (sq, controller) in [(0, 0), (1, 0), (12, 1)] {
        state.sites[sq as usize] = Some(Site::played(stream, controller, sq));
    }
    state.sites[13].as_mut().unwrap().flooded_at = Some(1);
    let cast = |sq, region| Action::CastMinion { hand_idx: 0, sq, region };
    let actions = expand_actions_without_hooks(&state, 0);
    let legal = [0, 1, 12, 13].map(|sq| cast(sq, Region::Surface));
    for action in legal {
        assert!(actions.contains(&action), "missing {action:?}");
        let mut branch = state.clone();
        apply(&mut branch, 0, action).unwrap();
        assert!(branch.units.iter().any(|u| u.card.def().name == "Lugbog Cat"));
    }
    let mana = state.available_mana(0);
    for action in [cast(2, Region::Surface), cast(12, Region::Underwater)] {
        assert!(!actions.contains(&action));
        assert!(apply(&mut state, 0, action).is_err());
    }
    assert_eq!(state.available_mana(0), mana);
    assert_eq!(state.players[0].hand.len(), 1);
}

#[test]
fn lugbog_cat_can_enter_a_land_site_when_summoned_without_casting() {
    let mut state = realm("Lugbog Cat");
    let id = summon_token_at(&mut state, "Lugbog Cat", 0, 2, Region::Surface).unwrap();
    assert_eq!(state.units[state.unit_index(id).unwrap()].sq, 2);
}

#[test]
fn sewer_rats_can_cast_under_opposing_sites_but_only_atop_allied_sites() {
    let mut state = realm("Sewer Rats");
    let stream = card_by_name("Stream").unwrap();
    state.sites[0] = Some(Site::played(stream, 0, 0));
    state.sites[12].as_mut().unwrap().controller = 1;
    state.sites[13] = Some(Site::played(stream, 1, 13));
    let cast = |sq, region| Action::CastMinion { hand_idx: 0, sq, region };
    let actions = expand_actions_without_hooks(&state, 0);
    for action in [cast(12, Region::Underground), cast(13, Region::Underwater), cast(0, Region::Surface)] {
        assert!(actions.contains(&action), "missing {action:?}");
        apply(&mut state.clone(), 0, action).unwrap();
    }
    for action in [cast(12, Region::Surface), cast(13, Region::Surface), cast(13, Region::Underground)] {
        assert!(!actions.contains(&action));
        assert!(apply(&mut state, 0, action).is_err());
    }
}

#[test]
fn corner_and_outer_column_cast_restrictions_preserve_site_ownership() {
    for (card, allowed_inner_row) in [("The Ninth Legion", false), ("Forsaken", true)] {
        let mut state = realm(card);
        let spire = card_by_name("Spire").unwrap();
        for sq in [0, 1, 2] {
            state.sites[sq as usize] = Some(Site::played(spire, 0, sq));
        }
        state.sites[4].as_mut().unwrap().controller = 1;
        for sq in [9, 15, 16] {
            state.sites[sq] = None;
        }
        let cast = |sq, region| Action::CastMinion { hand_idx: 0, sq, region };
        let actions = expand_actions_without_hooks(&state, 0);
        for (action, allowed) in [
            (cast(0, Region::Surface), true), (cast(1, Region::Surface), false),
            (cast(4, Region::Surface), false), (cast(5, Region::Surface), allowed_inner_row),
            (cast(9, Region::Void), allowed_inner_row), (cast(15, Region::Void), true),
            (cast(16, Region::Void), false),
        ] {
            assert_eq!(actions.contains(&action), allowed, "{card} {action:?}");
            assert_eq!(apply(&mut state.clone(), 0, action).is_ok(), allowed, "{card} {action:?}");
        }
    }
}

#[test]
fn dormant_monstrosity_counts_units_in_the_void_corner_and_its_adjacent_squares() {
    let mut state = realm("Dormant Monstrosity");
    let stream = card_by_name("Stream").unwrap();
    for sq in [2, 3] {
        state.sites[sq] = Some(Site::played(stream, 0, sq as u8));
    }
    state.sites[0] = None;
    state.sites[9] = None;
    for (player, sq) in [(0, 1), (1, 5), (1, 6)] {
        summon_token_at(&mut state, "Field Laborers", player, sq, Region::Surface).unwrap();
    }
    let payable = (state.available_mana(0) - 1) as u8;
    let mut scarce_mana = state.clone();
    assert!(scarce_mana.pay_mana(0, payable));
    let cast = |sq, region| Action::CastMinion { hand_idx: 0, sq, region };
    let corner = cast(0, Region::Void);
    assert!(!expand_actions_without_hooks(&scarce_mana, 0).contains(&corner));
    assert!(apply(&mut scarce_mana, 0, corner).is_err());

    summon_token_at(&mut state, "Forsaken", 1, 0, Region::Void).unwrap();
    for action in [cast(4, Region::Surface), cast(9, Region::Void)] {
        assert!(!expand_actions_without_hooks(&state, 0).contains(&action));
        assert!(apply(&mut state.clone(), 0, action).is_err());
    }
    assert!(state.pay_mana(0, payable));
    assert!(expand_actions_without_hooks(&state, 0).contains(&corner));
    apply(&mut state, 0, corner).unwrap();
    assert_eq!(state.available_mana(0), 0);
    assert!(state.units.iter().any(|u| u.card.def().name == "Dormant Monstrosity" && u.sq == 0));
}

#[test]
fn no_mans_land_blocks_summoning_at_its_site_and_in_front() {
    for (controller, protected_front, behind) in [(0, 17, 7), (1, 7, 17)] {
        let mut state = realm("Field Laborers");
        state.sites[12] = Some(Site::played(card_by_name("No Man's Land").unwrap(), controller, 12));
        let action = |sq, region| Action::CastMinion { hand_idx: 0, sq, region };
        let actions = expand_actions_without_hooks(&state, 0);
        for sq in [12, protected_front] {
            let prohibited = action(sq, Region::Surface);
            assert!(!actions.contains(&prohibited), "site {sq} is prohibited");
            assert!(apply(&mut state, 0, prohibited).is_err());
        }
        assert!(actions.contains(&action(behind, Region::Surface)));
        assert!(actions.contains(&action(11, Region::Surface)));
        assert!(summon_token_at(&mut state, "Foot Soldier", 1, 12, Region::Surface).is_none());
        assert!(summon_token_at(&mut state, "Foot Soldier", 1, protected_front, Region::Surface).is_none());
        assert!(summon_token_at(&mut state, "Cave Trolls", 1, protected_front, Region::Underground).is_none());
        let laborers = card_by_name("Field Laborers").unwrap();
        assert!(summon_token_at(&mut state, "Field Laborers", 1, 12, Region::Surface).is_none());
        assert!(state.players[1].banished.contains(&laborers));
        assert!(summon_token_at(&mut state, "Foot Soldier", 1, behind, Region::Surface).is_some());
        state.sites[12].as_mut().unwrap().silenced = true;
        assert!(expand_actions_without_hooks(&state, 0).contains(&action(protected_front, Region::Surface)));
        assert!(summon_token_at(&mut state, "Foot Soldier", 1, protected_front, Region::Surface).is_some());
    }
}

#[test]
fn kingdom_of_agartha_grants_burrowing_to_both_players_before_summoning_and_in_play() {
    let mut state = realm("Field Laborers");
    state.sites[12] = Some(Site::played(card_by_name("Kingdom of Agartha").unwrap(), 1, 12));
    state.sites[11].as_mut().unwrap().controller = 1;
    state.sites[13].as_mut().unwrap().controller = 1;
    let underground = Action::CastMinion { hand_idx: 0, sq: 5, region: Region::Underground };
    assert!(expand_actions_without_hooks(&state, 0).contains(&underground));
    apply(&mut state, 0, underground).unwrap();
    let unit = state.units.iter().find(|unit| unit.card.def().name == "Field Laborers").unwrap();
    assert_eq!(unit.region, Region::Underground);
    assert!(state.unit_keywords(unit).has(Keywords::BURROWING));
    assert!(state.reachable_by(unit, state.terrain_masks(), 1)[Region::Surface as usize] & (1 << 5) != 0);
    state.sites[12].as_mut().unwrap().silenced = true;
    let unit = state.units.iter().find(|unit| unit.card.def().name == "Field Laborers").unwrap();
    assert!(!state.unit_keywords(unit).has(Keywords::BURROWING));
}

#[test]
fn kingdom_requires_its_controllers_three_earth_affinity() {
    let mut state = realm("Field Laborers");
    state.sites[12] = Some(Site::played(card_by_name("Kingdom of Agartha").unwrap(), 1, 12));
    state.sites[11].as_mut().unwrap().controller = 1;
    let underground = Action::CastMinion { hand_idx: 0, sq: 5, region: Region::Underground };
    assert!(!expand_actions_without_hooks(&state, 0).contains(&underground));
    assert!(apply(&mut state, 0, underground).is_err());
    state.sites[13].as_mut().unwrap().controller = 1;
    assert!(expand_actions_without_hooks(&state, 0).contains(&underground));
}

#[test]
fn digging_team_grants_burrowing_only_after_an_allied_minion_occupies_a_nearby_site() {
    let mut state = realm("Field Laborers");
    let team = summon_token_at(&mut state, "Dwarven Digging Team", 0, 12, Region::Surface).unwrap();
    let underground = Action::CastMinion { hand_idx: 0, sq: 11, region: Region::Underground };
    assert!(!expand_actions_without_hooks(&state, 0).contains(&underground));
    assert!(apply(&mut state, 0, underground).is_err());
    let nearby = summon_token_at(&mut state, "Field Laborers", 0, 11, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Field Laborers", 1, 11, Region::Surface).unwrap();
    let distant = summon_token_at(&mut state, "Field Laborers", 0, 0, Region::Surface).unwrap();
    let has = |state: &GameState, id| state.unit_keywords(&state.units[state.unit_index(id).unwrap()]).has(Keywords::BURROWING);
    assert!(has(&state, nearby));
    assert!(!has(&state, enemy));
    assert!(!has(&state, distant));
    let underground = Loc { sq: 11, region: Region::Underground };
    state.turn += 1;
    assert!(expand_actions_without_hooks(&state, 0).contains(&Action::MoveUnit { unit_id: nearby, dest: underground }));
    let index = state.unit_index(team).unwrap();
    state.units[index].silenced = true;
    assert!(!has(&state, nearby));
}

#[test]
fn cerberus_and_mephistopheles_cast_only_at_their_avatars_location() {
    for name in ["Cerberus in Chains", "Mephistopheles"] {
        let mut state = realm(name);
        for sq in [0, 1] {
            state.sites[sq] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, sq as u8));
        }
        for sq in [4, 5, 6] {
            state.sites[sq] = Some(Site::played(card_by_name("Spire").unwrap(), 0, sq as u8));
        }
        let home = Action::CastMinion { hand_idx: 0, sq: 2, region: Region::Surface };
        let elsewhere = Action::CastMinion { hand_idx: 0, sq: 3, region: Region::Surface };
        let actions = expand_actions_without_hooks(&state, 0);
        assert!(actions.contains(&home), "{name} can be cast at the avatar");
        assert!(!actions.contains(&elsewhere), "{name} cannot be cast elsewhere");
        assert!(apply(&mut state, 0, elsewhere).is_err());
        state.sites[2].as_mut().unwrap().controller = 1;
        assert!(!expand_actions_without_hooks(&state, 0).iter().any(|action| matches!(action, Action::CastMinion { .. })));
        assert!(apply(&mut state, 0, home).is_err());
        state.sites[2].as_mut().unwrap().controller = 0;
        apply(&mut state, 0, home).unwrap();
    }
}

#[test]
fn cerberus_requires_its_controllers_avatar_for_direct_summons() {
    let mut state = realm("Field Laborers");
    let card = card_by_name("Cerberus in Chains").unwrap();
    assert!(summon_token_at(&mut state, "Cerberus in Chains", 0, 3, Region::Surface).is_none());
    assert!(state.players[0].banished.contains(&card));
    assert!(summon_token_at(&mut state, "Cerberus in Chains", 0, 2, Region::Surface).is_some());
    assert!(summon_token_at(&mut state, "Mephistopheles", 0, 3, Region::Surface).is_some());
}

#[test]
fn raise_dead_observes_summoning_restrictions_but_not_casting_restrictions() {
    for name in ["Cerberus in Chains", "Mephistopheles"] {
        let mut state = realm("Raise Dead");
        for sq in [4, 5] {
            state.sites[sq] = Some(Site::played(card_by_name("Spire").unwrap(), 0, sq as u8));
        }
        state.sites[2].as_mut().unwrap().controller = 1;
        let card = card_by_name(name).unwrap();
        state.players[1].cemetery.push(card);
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id: state.players[0].avatar_unit_id,
            target_sq: None,
            target_unit: None,
        };
        assert!(expand_actions_without_hooks(&state, 0).contains(&cast));
        apply(&mut state, 0, cast).unwrap();
        let at_avatar = Action::RaiseMinion { dest: Loc { sq: 2, region: Region::Surface } };
        let elsewhere = Action::RaiseMinion { dest: Loc { sq: 3, region: Region::Surface } };
        let actions = expand_actions_without_hooks(&state, 0);
        assert!(actions.contains(&at_avatar));
        if name == "Cerberus in Chains" {
            assert!(!actions.contains(&elsewhere));
            assert!(apply(&mut state, 0, elsewhere).is_err());
            apply(&mut state, 0, at_avatar).unwrap();
        } else {
            assert!(actions.contains(&elsewhere));
            apply(&mut state, 0, elsewhere).unwrap();
        }
        let unit = state.units.iter().find(|unit| unit.card == card).unwrap();
        assert_eq!((unit.owner, unit.controller), (1, 0));
    }
}

#[test]
fn follows_avatar_and_only_voluntary_steps_are_distance_limited() {
    let mut state = realm("Field Laborers");
    let id = summon_token_at(&mut state, "Cerberus in Chains", 0, 2, Region::Surface).unwrap();
    let avatar = state.players[0].avatar_unit_id;
    let step = |sq| Action::MoveUnit { unit_id: id, dest: Loc { sq, region: Region::Surface } };
    state.turn += 1;
    assert!(!expand_actions_without_hooks(&state, 0).contains(&step(3)));
    assert!(apply(&mut state, 0, step(3)).is_err());
    sorcery_engine::effects::move_unit_to(&mut state, avatar, 7, Region::Surface);
    let pos = |s: &GameState| s.units[s.unit_index(id).unwrap()].sq;
    assert_eq!(pos(&state), 7);
    sorcery_engine::effects::move_unit_to(&mut state, id, 12, Region::Surface);
    assert_eq!(pos(&state), 12);
    let offers = expand_actions_without_hooks(&state, 0);
    assert!(offers.contains(&step(7)));
    assert!(!offers.contains(&step(17)));
    assert!(apply(&mut state, 0, step(17)).is_err());
    let mut silenced = state.clone();
    let i = silenced.unit_index(id).unwrap();
    silenced.units[i].silenced = true;
    sorcery_engine::effects::move_unit_to(&mut silenced, avatar, 8, Region::Surface);
    assert_eq!(pos(&silenced), 12);
    apply(&mut state, 0, step(7)).unwrap();
    assert_eq!(pos(&state), 7);
}

#[test]
fn isolated_sites_follow_both_controllers_and_preserve_offer_order() {
    for player in [0, 1] {
        let mut s = realm("Lone Wolf");
        s.active_player = player;
        s.sites[3] = Some(Site::played(card_by_name("Spire").unwrap(), player, 3));
        s.players[1].hand = s.players[0].hand.clone();
        for site in s.sites.iter_mut().flatten() {
            site.controller = player;
        }
        summon_token_at(&mut s, "Foot Soldier", player, 7, Region::Surface).unwrap();
        summon_token_at(&mut s, "Foot Soldier", 1 - player, 12, Region::Surface).unwrap();
        let expected: Vec<_> = (0..20).filter(|&sq| {
            let near = sorcery_engine::grid::nearby_mask(sq, false);
            !s.units.iter().any(|u| u.controller == player && near & (1 << u.sq) != 0)
        }).collect();
        let actual: Vec<_> = expand_actions_without_hooks(&s, player).into_iter().filter_map(|action| match action {
            Action::CastMinion { hand_idx: 0, sq, region: Region::Surface } => Some(sq),
            _ => None,
        }).collect();
        assert_eq!(actual, expected);
    }
}
