use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn surface(sq: u8) -> Loc {
    Loc { sq, region: Region::Surface }
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card_by_name("Avatar of Air").unwrap(),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 17, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 1, sq as u8));
    }
    for (player, square) in [(0, 5), (1, 19)] {
        let index = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[index].sq = square;
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

#[test]
fn guile_sirens_lures_tapped_enemy_without_intercept_and_ward_absorbs() {
    let reg = StaticScriptRegistry::build();
    let mut state = realm();
    let sirens = summon_token_at(&mut state, "Guile Sirens", 1, 6, Region::Surface).unwrap();
    let _ally_blocker = summon_token_at(&mut state, "Foot Soldier", 1, 6, Region::Surface).unwrap();
    let tapped_enemy = summon_token_at(&mut state, "Bosk Troll", 0, 7, Region::Surface).unwrap();
    let idx = state.unit_index(tapped_enemy).unwrap();
    state.units[idx].tapped = true;
    let warded = summon_token_at(&mut state, "Apprentice Wizard", 0, 11, Region::Surface).unwrap();
    let underground = summon_token_at(&mut state, "Bosk Troll", 0, 7, Region::Underground).unwrap();
    let p0_avatar = state.players[0].avatar_unit_id;

    // Advance to P1's turn start.
    apply_action_with::<false, _>(&mut state, 0, Action::EndTurn, &reg, &mut vec![]).unwrap();

    assert!(expand_actions_with(&state, 0, &reg).is_empty());
    let offers = expand_actions_with(&state, 1, &reg);
    assert!(offers.contains(&Action::OrderStartTargetedTrigger {
        source_id: sirens,
        target_id: tapped_enemy,
    }));
    assert!(offers.contains(&Action::OrderStartTargetedTrigger {
        source_id: sirens,
        target_id: warded,
    }));
    assert!(!offers.contains(&Action::OrderStartTargetedTrigger {
        source_id: sirens,
        target_id: underground,
    }));
    assert!(!offers.contains(&Action::OrderStartTargetedTrigger {
        source_id: sirens,
        target_id: p0_avatar,
    }));

    // Invalid direct submissions fail with state unchanged.
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::OrderStartTargetedTrigger {
                source_id: sirens,
                target_id: tapped_enemy,
            },
            &reg,
            &mut vec![],
        )
        .is_err()
    );
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            1,
            Action::OrderStartTargetedTrigger {
                source_id: sirens,
                target_id: underground,
            },
            &reg,
            &mut vec![],
        )
        .is_err()
    );
    assert_eq!(unit(&state, tapped_enemy).sq, 7);

    // Targeting tapped enemy moves it to 6 without triggering intercept.
    apply_action_with::<false, _>(
        &mut state,
        1,
        Action::OrderStartTargetedTrigger {
            source_id: sirens,
            target_id: tapped_enemy,
        },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert_eq!(unit(&state, tapped_enemy).sq, 6);
    assert!(unit(&state, tapped_enemy).tapped);
    assert_eq!(state.phase, Phase::Start);
    assert!(
        expand_actions_with(&state, 1, &reg)
            .iter()
            .any(|a| matches!(a, Action::DrawChoice { .. })),
        "forced step must not trigger intercept"
    );

    // Ward absorbs the forced step on a fresh turn.
    let mut ward_state = realm();
    let sirens2 = summon_token_at(&mut ward_state, "Guile Sirens", 1, 6, Region::Surface).unwrap();
    let warded2 = summon_token_at(&mut ward_state, "Apprentice Wizard", 0, 11, Region::Surface).unwrap();
    let ward_idx = ward_state.unit_index(warded2).unwrap();
    ward_state.units[ward_idx].ward = true;
    assert!(unit(&ward_state, warded2).ward);
    apply_action_with::<false, _>(&mut ward_state, 0, Action::EndTurn, &reg, &mut vec![]).unwrap();
    apply_action_with::<false, _>(
        &mut ward_state,
        1,
        Action::OrderStartTargetedTrigger {
            source_id: sirens2,
            target_id: warded2,
        },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert!(!unit(&ward_state, warded2).ward);
    assert_eq!(unit(&ward_state, warded2).sq, 11);
}

#[test]
fn guile_sirens_oversized_enemy_step_choice_movement_keywords_and_no_displacement_when_here() {
    let reg = StaticScriptRegistry::build();
    let mut state = realm();
    let sirens = summon_token_at(&mut state, "Guile Sirens", 1, 0, Region::Surface).unwrap();
    let giant = summon_token_at(&mut state, "Mountain Giant", 0, 6, Region::Surface).unwrap();

    apply_action_with::<false, _>(&mut state, 0, Action::EndTurn, &reg, &mut vec![]).unwrap();
    apply_action_with::<false, _>(
        &mut state,
        1,
        Action::OrderStartTargetedTrigger {
            source_id: sirens,
            target_id: giant,
        },
        &reg,
        &mut vec![],
    )
    .unwrap();

    // Oversized enemy at sq 6 has two shortest-path steps toward sq 0: sq 5 and sq 1.
    let step_offers = expand_actions_with(&state, 1, &reg);
    assert!(step_offers.contains(&Action::ChooseDestination { dest: surface(5) }));
    assert!(step_offers.contains(&Action::ChooseDestination { dest: surface(1) }));

    apply_action_with::<false, _>(
        &mut state,
        1,
        Action::ChooseDestination { dest: surface(1) },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert_eq!(unit(&state, giant).sq, 1);

    // Movement keywords: Submerged minion at (6, Underwater) steps to (1, Underwater), not (5, Valley).
    let mut water_state = realm();
    water_state.sites[0] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 0));
    water_state.sites[1] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 1));
    water_state.sites[6] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 6));
    let sirens_water = summon_token_at(&mut water_state, "Guile Sirens", 1, 0, Region::Underwater).unwrap();
    let shark = summon_token_at(&mut water_state, "Giant Shark", 0, 6, Region::Underwater).unwrap();
    apply_action_with::<false, _>(&mut water_state, 0, Action::EndTurn, &reg, &mut vec![]).unwrap();
    apply_action_with::<false, _>(
        &mut water_state,
        1,
        Action::OrderStartTargetedTrigger {
            source_id: sirens_water,
            target_id: shark,
        },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert_eq!(unit(&water_state, shark).sq, 1);
    assert_eq!(unit(&water_state, shark).region, Region::Underwater);

    // Already occupying Guile Sirens' location -> no displacement.
    let mut here_state = realm();
    let sirens_here = summon_token_at(&mut here_state, "Guile Sirens", 1, 0, Region::Surface).unwrap();
    let giant_here = summon_token_at(&mut here_state, "Mountain Giant", 0, 0, Region::Surface).unwrap();
    apply_action_with::<false, _>(&mut here_state, 0, Action::EndTurn, &reg, &mut vec![]).unwrap();
    apply_action_with::<false, _>(
        &mut here_state,
        1,
        Action::OrderStartTargetedTrigger {
            source_id: sirens_here,
            target_id: giant_here,
        },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert_eq!(unit(&here_state, giant_here).sq, 0);
}

/// The start of the Sirens' controller's turn, with their ability used on `target`.
fn call(state: &mut GameState, source_id: u16, target_id: u16) -> Vec<Loc> {
    let reg = StaticScriptRegistry::build();
    apply_action_with::<false, _>(state, 0, Action::EndTurn, &reg, &mut vec![]).unwrap();
    let order = Action::OrderStartTargetedTrigger { source_id, target_id };
    apply_action_with::<false, _>(state, 1, order, &reg, &mut vec![]).unwrap();
    expand_actions_with(state, 1, &reg).into_iter().filter_map(|action| match action {
        Action::ChooseDestination { dest } => Some(dest),
        _ => None,
    }).collect()
}

#[test]
fn guile_sirens_draw_an_oversized_enemy_by_the_part_their_controller_chooses() {
    // FAQ eXfZjLHocReFQIApZdNkUO: the Giant is on 1, 2, 6 and 7, and the Sirens are on 7. By its part on 2 it goes
    // north, by its part on 6 it goes east, and by its part on 7 it stays.
    let reg = StaticScriptRegistry::build();
    for dest in [6, 2, 1] {
        let mut state = realm();
        let sirens = summon_token_at(&mut state, "Guile Sirens", 1, 7, Region::Surface).unwrap();
        let giant = summon_token_at(&mut state, "Mountain Giant", 0, 1, Region::Surface).unwrap();
        let mut choices = call(&mut state, sirens, giant);
        choices.sort_by_key(|at| at.sq);
        assert_eq!(choices, [surface(1), surface(2), surface(6)]);
        let action = Action::ChooseDestination { dest: surface(dest) };
        apply_action_with::<false, _>(&mut state, 1, action, &reg, &mut vec![]).unwrap();
        assert_eq!(unit(&state, giant).sq, dest);
        assert!(expand_actions_with(&state, 1, &reg).iter().any(|a| matches!(a, Action::DrawChoice { .. })));
    }
}

#[test]
fn guile_sirens_draw_a_voidwalker_through_the_void() {
    // FAQ eXfZjLHocReFQIApZdNkCK: a unit that takes a step uses its own movement abilities.
    for (name, choices) in [
        ("Spectral Stalker", vec![Loc { sq: 7, region: Region::Void }, Loc { sq: 11, region: Region::Void }]),
        ("Bosk Troll", vec![]),
    ] {
        let mut state = realm();
        for sq in [7, 11, 13, 17] {
            state.sites[sq] = None;
        }
        let sirens = summon_token_at(&mut state, "Guile Sirens", 1, 6, Region::Surface).unwrap();
        let enemy = summon_token_at(&mut state, name, 0, 12, Region::Surface).unwrap();
        assert_eq!(call(&mut state, sirens, enemy), choices, "{name}");
        assert_eq!(unit(&state, enemy).sq, 12);
    }
}
