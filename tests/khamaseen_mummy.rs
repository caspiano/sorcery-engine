use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn surface(sq: u8) -> Loc {
    Loc { sq, region: Region::Surface }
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
    state.sites[0] = Some(Site::played(card("Arid Desert"), 0, 0));
    state.sites[1] = Some(Site::played(card("Stream"), 0, 1));
    state.sites[2] = Some(Site::played(card("Stream"), 0, 2));
    state.sites[5] = Some(Site::played(card("Red Desert"), 1, 5));
    state.sites[6] = Some(Site::played(card("Stream"), 1, 6));
    state.sites[19] = Some(Site::played(card("Stream"), 1, 19));
    for (owner, sq) in [(0, 0), (1, 19)] {
        let avatar = state.players[owner].avatar_unit_id;
        let idx = state.unit_index(avatar).unwrap();
        state.units[idx].sq = sq;
    }
    state
}

#[test]
fn khamaseen_mummy_unburrow_offers_nearby_deserts_and_decline_with_controller_ownership() {
    let mut state = realm();
    let reg = StaticScriptRegistry::build();
    let mummy = summon_token_at(&mut state, "Khamaseen Mummy", 0, 1, Region::Underground)
        .expect("summon Khamaseen Mummy underground");
    let idx = state.unit_index(mummy).unwrap();
    state.units[idx].entered_turn = state.turn - 1;
    let enemy_id = summon_token_at(&mut state, "Foot Soldier", 1, 6, Region::Surface)
        .expect("summon Foot Soldier");

    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::MoveUnit { unit_id: mummy, dest: surface(1) },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();

    // Controller P0 chooses between P0's Arid Desert (0), P1's Red Desert (5), or decline.
    assert!(expand_actions_with(&state, 1, &reg).is_empty());
    let offers = expand_actions_with(&state, 0, &reg);
    assert!(offers.contains(&Action::ChooseGenesisTarget {
        id: None,
        at: Some(surface(0)),
    }));
    assert!(offers.contains(&Action::ChooseGenesisTarget {
        id: None,
        at: Some(surface(5)),
    }));
    assert!(offers.contains(&Action::ChooseGenesisTarget { id: None, at: None }));

    // Opponent cannot respond and non-Desert square is rejected without mutating state.
    let before = state.clone();
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            1,
            Action::ChooseGenesisTarget { id: None, at: None },
            &reg,
            &mut Vec::new(),
        )
        .is_err()
    );
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::ChooseGenesisTarget {
                id: None,
                at: Some(surface(1)),
            },
            &reg,
            &mut Vec::new(),
        )
        .is_err()
    );
    assert_eq!(state.unit_index(enemy_id).is_some(), before.unit_index(enemy_id).is_some());

    // Pick opponent's Red Desert (sq 5); Khamaseen Mummy's controller (P0) controls Scorch.
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::ChooseGenesisTarget {
            id: None,
            at: Some(surface(5)),
        },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(expand_actions_with(&state, 1, &reg).is_empty());
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::ChooseSiteGenesisTarget {
            source_sq: 5,
            target_sq: 6,
        },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();

    assert!(state.unit_index(enemy_id).is_none(), "Red Desert Scorch should kill Foot Soldier");
}

#[test]
fn khamaseen_mummy_decline_ordinary_movement_and_no_nearby_desert() {
    let mut state = realm();
    let reg = StaticScriptRegistry::build();
    let mummy = summon_token_at(&mut state, "Khamaseen Mummy", 0, 1, Region::Underground)
        .expect("summon Khamaseen Mummy underground");
    let idx = state.unit_index(mummy).unwrap();
    state.units[idx].entered_turn = state.turn - 1;
    let enemy_id = summon_token_at(&mut state, "Foot Soldier", 1, 6, Region::Surface)
        .expect("summon Foot Soldier");

    // Unburrow and decline.
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::MoveUnit { unit_id: mummy, dest: surface(1) },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::ChooseGenesisTarget { id: None, at: None },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(state.unit_index(enemy_id).is_some());

    // Ordinary surface movement near a Desert must not trigger.
    let idx = state.unit_index(mummy).unwrap();
    state.units[idx].tapped = false;
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::MoveUnit { unit_id: mummy, dest: surface(2) },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(
        !expand_actions_with(&state, 0, &reg)
            .iter()
            .any(|a| matches!(a, Action::ChooseGenesisTarget { .. })),
        "ordinary surface movement must not trigger Khamaseen Mummy"
    );

    // Unburrowing with no nearby Deserts must not open a prompt.
    let mummy2 = summon_token_at(&mut state, "Khamaseen Mummy", 0, 19, Region::Underground)
        .expect("summon second Mummy");
    let idx2 = state.unit_index(mummy2).unwrap();
    state.units[idx2].entered_turn = state.turn - 1;
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::MoveUnit { unit_id: mummy2, dest: surface(19) },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(
        !expand_actions_with(&state, 0, &reg)
            .iter()
            .any(|a| matches!(a, Action::ChooseGenesisTarget { .. })),
        "unburrowing with no nearby Desert must not open a prompt"
    );
}
