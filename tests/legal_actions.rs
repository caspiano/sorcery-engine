use sorcery_engine::session::Player;
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, AttackTarget, DeckChoice, DeckSpec, apply_action_without_hooks, create_game_in_format, create_game_with_first, SiteTarget};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

#[test]
fn large_decks_keep_all_cards_and_only_lose_on_an_empty_draw() {
    use sorcery_engine::cards::CardType;
    use sorcery_engine::engine::{draw_atlas, draw_spellbook};
    use sorcery_engine::generated_cards::CARDS;

    let deck = DeckSpec {
        avatar: card("Sorcerer"),
        atlas: CARDS.iter().filter(|def| def.card_type == CardType::Site && !def.is_token)
            .take(40).map(|def| CardId(def.id)).collect(),
        spellbook: CARDS.iter().filter(|def| !matches!(def.card_type, CardType::Site | CardType::Avatar) && !def.is_token)
            .take(83).map(|def| CardId(def.id)).collect(),
        collection: Vec::new(),
    };
    let mut expected: Vec<_> = deck.atlas.iter().chain(&deck.spellbook).map(|id| id.0).collect();
    expected.sort_unstable();
    let original = create_game_with_first([deck.clone(), deck], 42, 0);
    let mut replay = original.clone();
    assert_eq!(replay.players[0].atlas.len(), 37);
    assert_eq!(replay.players[0].spellbook.len(), 80);

    draw_atlas(&mut replay, 0, 37);
    draw_spellbook(&mut replay, 0, 80);
    assert!(!replay.decked_out);
    let mut actual: Vec<_> = replay.players[0].hand.iter().map(|id| id.0).collect();
    actual.sort_unstable();
    assert_eq!(actual, expected);
    draw_spellbook(&mut replay, 0, 1);
    assert!(replay.decked_out);
    assert_eq!(replay.winner, Some(1));
    assert_eq!(original.players[0].spellbook.len(), 80);
}

fn game() -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card("Avatar of Fire"),
        atlas: [
            "Valley",
            "Arid Desert",
            "Active Volcano",
            "River of Flame",
            "Vast Desert",
        ]
        .into_iter()
        .map(card)
        .collect(),
        spellbook: [
            "Fireball",
            "Begone!",
            "Firebolts",
            "Flaming Skull",
            "Bull Whip",
        ]
        .into_iter()
        .map(card)
        .collect(),
    };
    create_game_in_format([deck(), deck()], 42, 0, GameFormat::Constructed)
}

#[test]
fn opening_choices_include_all_ordered_returns_of_up_to_three_cards() {
    let state = game();
    let actions = expand_actions_without_hooks(&state, 0);
    assert_eq!(actions.len(), 1 + 6 + 6 * 5 + 6 * 5 * 4);
    assert!(actions.contains(&Action::Mulligan {
        count: 3,
        indices: [4, 1, 0]
    }));
    for action in actions {
        let mut next = state.clone();
        apply_action_without_hooks(&mut next, 0, action).unwrap();
        assert_eq!(next.players[0].hand.len(), 6);
        assert!(expand_actions_without_hooks(&next, 0).is_empty());
    }
}

#[test]
fn invalid_mulligan_does_not_mutate_any_pile_or_the_hand() {
    let mut state = game();
    let original = state.players[0].clone();
    for indices in [[2, 2, 0], [5, 1, 7]] {
        assert!(apply_action_without_hooks(&mut state, 0, Action::Mulligan { count: 3, indices }).is_err());
        let player = &state.players[0];
        assert_eq!(player.hand.as_slice(), original.hand.as_slice());
        assert_eq!(player.atlas.as_slice(), original.atlas.as_slice());
        assert_eq!(player.spellbook.as_slice(), original.spellbook.as_slice());
        assert!(!player.kept_hand);
    }
}

#[test]
fn mulligan_preserves_the_selected_bottom_order_within_a_pile() {
    let mut state = game();
    let first = state.players[0].hand[0];
    let second = state.players[0].hand[2];
    apply_action_without_hooks(
        &mut state,
        0,
        Action::Mulligan {
            count: 2,
            indices: [0, 2, 0],
        },
    )
    .unwrap();
    assert_eq!(&state.players[0].atlas[..2], &[second, first]);
}

fn realm() -> GameState {
    let mut state = game();
    state.phase = Phase::Main;
    state.turn = 3;
    state.sites[2] = Some(Site::played(card("Valley"), 0, 2));
    // Passes on later turns require both Avatars to have a site beneath them.
    state.sites[17] = Some(Site::played(card("Valley"), 1, 17));
    state
}

fn ground_artifact(state: &mut GameState, name: &str) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        facing: 0,
        id,
        card: card(name),
        owner: 1,
        controller: 1,
        sq: 2,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
    });
    id
}

#[test]
fn pickup_and_drop_are_available_without_tapping_but_only_once_each() {
    let mut state = realm();
    let unit_id = state.avatar_of(0).unwrap().id;
    let artifact_id = ground_artifact(&mut state, "Bull Whip");
    let next = ground_artifact(&mut state, "Flaming Sword");
    let pick_up = Action::PickUp {
        unit_id,
        artifact_id,
    };
    let drop = Action::Drop {
        unit_id,
        artifact_id,
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&pick_up));
    apply_action_without_hooks(&mut state, 0, pick_up).unwrap();
    assert!(!state.avatar_of(0).unwrap().tapped);
    let second = Action::PickUp {
        unit_id,
        artifact_id: next,
    };
    assert!(!expand_actions_without_hooks(&state, 0).contains(&second));
    assert!(apply_action_without_hooks(&mut state, 0, second).is_err());
    assert!(expand_actions_without_hooks(&state, 0).contains(&drop));
    apply_action_without_hooks(&mut state, 0, drop).unwrap();
    assert_eq!(state.artifacts[0].carried_by, None);
}

#[test]
fn a_unit_that_attacked_cannot_drop_an_artifact_that_turn() {
    let mut state = realm();
    let unit_id = state.avatar_of(0).unwrap().id;
    let artifact_id = ground_artifact(&mut state, "Bull Whip");
    apply_action_without_hooks(
        &mut state,
        0,
        Action::PickUp {
            unit_id,
            artifact_id,
        },
    )
    .unwrap();
    let enemy = summon_token_at(&mut state, "Skeleton", 1, 2, Region::Surface).unwrap();
    apply_action_without_hooks(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: unit_id,
            target_id: enemy,
        },
    )
    .unwrap();
    let drop = Action::Drop {
        unit_id,
        artifact_id,
    };
    assert!(!expand_actions_without_hooks(&state, 0).contains(&drop));
    assert!(apply_action_without_hooks(&mut state, 0, drop).is_err());
    assert_eq!(state.artifacts[0].carried_by, Some(unit_id));
}

#[test]
fn one_pickup_or_drop_can_select_multiple_artifacts_atomically() {
    let mut state = realm();
    let unit_id = state.avatar_of(0).unwrap().id;
    ground_artifact(&mut state, "Bull Whip");
    ground_artifact(&mut state, "Flaming Sword");
    let take_both = expand_actions_without_hooks(&state, 0)
        .into_iter()
        .find(|&action| {
            let mut next = state.clone();
            apply_action_without_hooks(&mut next, 0, action).is_ok()
                && next
                    .artifacts
                    .iter()
                    .filter(|a| a.carried_by == Some(unit_id))
                    .count()
                    == 2
        })
        .expect("one action can pick up both artifacts");
    apply_action_without_hooks(&mut state, 0, take_both).unwrap();
    let drop_both = expand_actions_without_hooks(&state, 0)
        .into_iter()
        .find(|&action| {
            let mut next = state.clone();
            apply_action_without_hooks(&mut next, 0, action).is_ok()
                && next.artifacts.iter().all(|a| a.carried_by.is_none())
        })
        .expect("one action can drop both artifacts");
    apply_action_without_hooks(&mut state, 0, drop_both).unwrap();
    assert!(
        state
            .artifacts
            .iter()
            .all(|artifact| artifact.carried_by.is_none())
    );
}

#[test]
fn pickup_rejects_automatons_and_magnetism_before_changing_the_board() {
    let mut state = realm();
    let unit_id = state.avatar_of(0).unwrap().id;
    let automaton = ground_artifact(&mut state, "Clay Golem");
    assert!(
        apply_action_without_hooks(
            &mut state,
            0,
            Action::PickUp {
                unit_id,
                artifact_id: automaton
            }
        )
        .is_err()
    );
    let relic = ground_artifact(&mut state, "Bull Whip");
    ground_artifact(&mut state, "Red Rock of Ravannis");
    assert!(
        apply_action_without_hooks(
            &mut state,
            0,
            Action::PickUp {
                unit_id,
                artifact_id: relic
            }
        )
        .is_err()
    );
    assert!(
        state
            .artifacts
            .iter()
            .all(|artifact| artifact.carried_by.is_none())
    );
}

fn mounted_realm() -> (GameState, u16, u16, u16, u16) {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Valley"), 0, 3));
    state.sites[4] = Some(Site::played(card("Valley"), 0, 4));
    let carrier = summon_token_at(&mut state, "Beast of Burden", 0, 2, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Beast of Burden", 0, 2, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    (state, carrier, first, second, enemy)
}

fn move_to(unit_id: u16, sq: u8) -> Action {
    Action::MoveUnit {
        unit_id,
        dest: sorcery_engine::grid::Loc {
            sq,
            region: Region::Surface,
        },
    }
}

fn location(state: &GameState, unit: u16) -> Option<u8> {
    state.unit_index(unit).map(|index| state.units[index].sq)
}

#[test]
fn beast_of_burden_can_pick_up_two_allied_minions_and_an_artifact_in_one_action() {
    let (mut state, carrier, first, second, enemy) = mounted_realm();
    ground_artifact(&mut state, "Bull Whip");
    state.turn += 1;
    let moves_cargo = |next: &GameState| {
        location(next, first) == Some(3)
            && location(next, second) == Some(3)
            && next.artifacts[0].sq == 3
    };
    let pick_up = expand_actions_without_hooks(&state, 0)
        .into_iter()
        .find(|&action| {
            let mut next = state.clone();
            apply_action_without_hooks(&mut next, 0, action).is_ok()
                && apply_action_without_hooks(&mut next, 0, move_to(carrier, 3)).is_ok()
                && moves_cargo(&next)
        })
        .expect("Beast of Burden can mount both minions and take the artifact");
    apply_action_without_hooks(&mut state, 0, pick_up).unwrap();
    apply_action_without_hooks(&mut state, 0, move_to(carrier, 3)).unwrap();
    assert!(moves_cargo(&state));
    assert_eq!(location(&state, enemy), Some(2));
    assert_eq!(state.avatar_of(0).unwrap().sq, 2);
    assert!(!state.units[state.unit_index(first).unwrap()].tapped);
}

fn cargo_slots(state: &GameState, units: &[u16]) -> u64 {
    units
        .iter()
        .fold(0, |mask, &id| mask | (1 << state.unit_index(id).unwrap()))
}

#[test]
fn mixed_cargo_commits_pickup_and_drop_and_refuses_invalid_subsets_atomically() {
    let (mut state, carrier, first, second, enemy) = mounted_realm();
    ground_artifact(&mut state, "Bull Whip");
    let still_carried = ground_artifact(&mut state, "Flaming Sword");
    let still_loose = ground_artifact(&mut state, "Treasure");
    let units = cargo_slots(&state, &[first, second]);
    let wrong = units | cargo_slots(&state, &[enemy]);
    for picking_up in [true, false] {
        let select = |units| if picking_up {
            Action::PickUpCargo { unit_id: carrier, artifacts: 3, units }
        } else {
            Action::DropCargo { unit_id: carrier, artifacts: 1, units }
        };
        let before = format!("{state:?}");
        assert!(!expand_actions_without_hooks(&state, 0).contains(&select(wrong)));
        assert_eq!(
            apply_action_without_hooks(&mut state, 0, select(wrong)),
            Err("cannot move the selected passengers"),
        );
        assert_eq!(format!("{state:?}"), before);
        assert!(expand_actions_without_hooks(&state, 0).contains(&select(units)));
        apply_action_without_hooks(&mut state, 0, select(units)).unwrap();
        for rider in [first, second] {
            assert_eq!(state.units[state.unit_index(rider).unwrap()].carried_by, picking_up.then_some(carrier));
        }
        let artifact = state.artifacts[0];
        assert_eq!(artifact.carried_by, picking_up.then_some(carrier));
        assert_eq!((artifact.owner, artifact.sq), (1, 2));
        let controller = state.realm.controller(artifact.id.try_into().unwrap());
        assert_eq!(controller, picking_up.then_some(0), "its bearer's side, or nobody");
        let repeat = if picking_up {
            Action::PickUp { unit_id: carrier, artifact_id: still_loose }
        } else {
            Action::Drop { unit_id: carrier, artifact_id: still_carried }
        };
        assert_eq!(state.artifacts[1].carried_by, Some(carrier));
        assert_eq!(state.artifacts[2].carried_by, None);
        assert!(!expand_actions_without_hooks(&state, 0).contains(&repeat));
        let committed = format!("{state:?}");
        assert_eq!(apply_action_without_hooks(&mut state, 0, repeat), Err("cannot move the selected artifacts"));
        assert_eq!(format!("{state:?}"), committed);
    }
}

#[test]
fn thieving_magpie_transfers_control_without_changing_artifact_ownership() {
    let mut state = realm();
    let unit_id = summon_token_at(&mut state, "Thieving Magpie", 0, 2, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let artifact_id = ground_artifact(&mut state, "Philosopher's Stone");
    state.artifacts[0].carried_by = Some(enemy);
    let action = Action::PickUp { unit_id, artifact_id };
    assert!(expand_actions_without_hooks(&state, 0).contains(&action));
    apply_action_without_hooks(&mut state, 0, action).unwrap();
    let artifact = state.artifacts[0];
    assert_eq!((artifact.owner, artifact.carried_by), (1, Some(unit_id)));
    assert_eq!(state.realm.controller(artifact_id.try_into().unwrap()), Some(0));
}

#[test]
fn beast_leaves_passengers_that_cannot_enter_gnome_hollows_behind() {
    let (mut state, carrier, small_rider, _, _) = mounted_realm();
    state.sites[3] = Some(Site::played(card("Gnome Hollows"), 0, 3));
    let large_rider =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    state.turn += 1;
    let pickup = Action::PickUpCargo {
        unit_id: carrier,
        artifacts: 0,
        units: cargo_slots(&state, &[small_rider, large_rider]),
    };
    apply_action_without_hooks(&mut state, 0, pickup).unwrap();
    apply_action_without_hooks(&mut state, 0, move_to(carrier, 3)).unwrap();
    assert_eq!(location(&state, carrier), Some(3));
    assert_eq!(location(&state, small_rider), Some(3));
    assert_eq!(location(&state, large_rider), Some(2));
    assert_eq!(
        state.units[state.unit_index(large_rider).unwrap()].carried_by,
        None
    );
}

#[test]
fn disabling_a_carrier_releases_its_passengers() {
    let (mut state, carrier, rider, _, _) = mounted_realm();
    let pickup = Action::PickUpCargo {
        unit_id: carrier,
        artifacts: 0,
        units: cargo_slots(&state, &[rider]),
    };
    apply_action_without_hooks(&mut state, 0, pickup).unwrap();
    let ci = state.unit_index(carrier).unwrap();
    state.units[ci].disabled = true;
    sorcery_engine::engine::check_state_based(&mut state);
    assert_eq!(
        state.units[state.unit_index(rider).unwrap()].carried_by,
        None
    );
}

#[test]
fn nested_cargo_moves_together_and_carrying_loops_are_illegal() {
    let (mut state, outer, rider, inner, _) = mounted_realm();
    state.turn += 1;
    let takes_rider = Action::PickUpCargo {
        unit_id: inner,
        artifacts: 0,
        units: cargo_slots(&state, &[rider]),
    };
    let takes_inner = Action::PickUpCargo {
        unit_id: outer,
        artifacts: 0,
        units: cargo_slots(&state, &[inner]),
    };
    apply_action_without_hooks(&mut state, 0, takes_rider).unwrap();
    apply_action_without_hooks(&mut state, 0, takes_inner).unwrap();
    apply_action_without_hooks(&mut state, 0, move_to(outer, 3)).unwrap();
    assert_eq!(
        (location(&state, inner), location(&state, rider)),
        (Some(3), Some(3))
    );
    apply_action_without_hooks(&mut state, 0, Action::EndTurn).unwrap();
    state.phase = Phase::Main;
    apply_action_without_hooks(&mut state, 1, Action::EndTurn).unwrap();
    state.phase = Phase::Main;
    let loop_action = Action::PickUpCargo {
        unit_id: inner,
        artifacts: 0,
        units: cargo_slots(&state, &[outer]),
    };
    assert!(!expand_actions_without_hooks(&state, 0).contains(&loop_action));
    assert!(apply_action_without_hooks(&mut state, 0, loop_action).is_err());
    apply_action_without_hooks(&mut state, 0, move_to(rider, 4)).unwrap();
    assert_eq!(
        state.units[state.unit_index(rider).unwrap()].carried_by,
        None
    );
    assert_eq!(location(&state, inner), Some(3));
    let drop = Action::DropCargo {
        unit_id: outer,
        artifacts: 0,
        units: cargo_slots(&state, &[inner]),
    };
    apply_action_without_hooks(&mut state, 0, drop).unwrap();
    assert_eq!(
        state.units[state.unit_index(inner).unwrap()].carried_by,
        None
    );
}

#[test]
fn carrier_removal_releases_its_passengers_unless_the_effect_banishes_cargo() {
    let (mut state, carrier, rider, _, _) = mounted_realm();
    let pickup = Action::PickUpCargo {
        unit_id: carrier,
        artifacts: 0,
        units: cargo_slots(&state, &[rider]),
    };
    apply_action_without_hooks(&mut state, 0, pickup).unwrap();
    let mut disintegrated = state.clone();
    sorcery_engine::effects::banish_minion(&mut disintegrated, carrier, true);
    assert!(disintegrated.unit_index(rider).is_none());
    sorcery_engine::effects::banish_minion(&mut state, carrier, false);
    assert_eq!(
        state.units[state.unit_index(rider).unwrap()].carried_by,
        None
    );
    assert_eq!(location(&state, rider), Some(2));
}

#[test]
fn an_untapped_unit_can_move_and_then_choose_to_fight_an_enemy() {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Valley"), 1, 3));
    let attacker =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    state.turn += 1;
    let movement = move_to(attacker, 3);
    assert!(expand_actions_without_hooks(&state, 0).contains(&movement));
    apply_action_without_hooks(&mut state, 0, movement).unwrap();
    let attack = Action::ChooseMoveAttack { attacker_id: attacker, target: Some(AttackTarget::Unit(defender)) };
    assert!(expand_actions_without_hooks(&state, 0).contains(&attack));
    apply_action_without_hooks(&mut state, 0, attack).unwrap();
    assert!(state.units[state.unit_index(attacker).unwrap()].tapped);
    assert_eq!(location(&state, attacker), Some(3));
    assert!(state.players[1].cemetery.contains(&card("Field Laborers")));
}

#[test]
fn a_unit_can_move_and_then_choose_to_attack_an_enemy_site() {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Valley"), 1, 3));
    let attacker = summon_token_at(&mut state, "Beast of Burden", 0, 2, Region::Surface).unwrap();
    state.turn += 1;
    let life = state.avatar_of(1).unwrap().life;
    let movement = move_to(attacker, 3);
    assert!(expand_actions_without_hooks(&state, 0).contains(&movement));
    apply_action_without_hooks(&mut state, 0, movement).unwrap();
    assert_eq!(state.avatar_of(1).unwrap().life, life);
    let attack = Action::ChooseMoveAttack { attacker_id: attacker, target: Some(AttackTarget::Site) };
    assert!(expand_actions_without_hooks(&state, 0).contains(&attack));
    apply_action_without_hooks(&mut state, 0, attack).unwrap();
    assert_eq!(state.avatar_of(1).unwrap().life, life - 2);
    assert!(state.units[state.unit_index(attacker).unwrap()].tapped);
}

#[test]
fn direct_attacks_reject_summoning_sickness_and_illegal_targets_without_tapping() {
    use sorcery_engine::cards::Keywords;
    let mut state = realm();
    let attacker = summon_token_at(&mut state, "Beast of Burden", 0, 2, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let attack = Action::AttackUnit {
        attacker_id: attacker,
        target_id: target,
    };
    assert!(apply_action_without_hooks(&mut state, 0, attack).is_err());
    state.turn += 1;
    let ti = state.unit_index(target).unwrap();
    state.units[ti].stealth = true;
    assert!(!expand_actions_without_hooks(&state, 0).contains(&attack));
    assert!(apply_action_without_hooks(&mut state, 0, attack).is_err());
    state.units[ti].stealth = false;
    state.units[ti].temp_keywords = Keywords(Keywords::AIRBORNE);
    assert!(!expand_actions_without_hooks(&state, 0).contains(&attack));
    assert!(apply_action_without_hooks(&mut state, 0, attack).is_err());
    assert!(!state.units[state.unit_index(attacker).unwrap()].tapped);
    assert_eq!(state.units[ti].damage, 0);
}

#[test]
fn combat_damage_breaks_a_ward_instead_of_killing_its_bearer() {
    let mut state = realm();
    let attacker =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    state.turn += 1;
    let ti = state.unit_index(target).unwrap();
    state.units[ti].ward = true;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: target,
        },
    )
    .unwrap();
    let target = state.units[state.unit_index(target).expect("ward absorbs the hit")];
    assert!(!target.ward);
    assert_eq!(target.damage, 0);
}

#[test]
fn move_and_attack_cannot_use_a_route_through_a_site_the_attacker_cannot_enter() {
    use sorcery_engine::grid::Loc;
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Gnome Hollows"), 0, 3));
    state.sites[4] = Some(Site::played(card("Valley"), 1, 4));
    let attacker = summon_token_at(&mut state, "Namira Cheetah", 0, 2, Region::Surface).unwrap();
    let ai = state.unit_index(attacker).unwrap();
    state.units[ai].power_mod = 1;
    state.turn += 1;
    let dest = Loc {
        sq: 4,
        region: Region::Surface,
    };
    let attack = Action::MoveAndAttack {
        attacker_id: attacker,
        dest,
        target: AttackTarget::Site,
    };
    let expected_life = state.avatar_of(1).unwrap().life;
    assert!(!expand_actions_without_hooks(&state, 0).contains(&attack));
    assert!(apply_action_without_hooks(&mut state, 0, attack).is_err());
    assert_eq!(location(&state, attacker), Some(2));
    assert!(!state.units[ai].tapped);
    assert_eq!(state.avatar_of(1).unwrap().life, expected_life);

    state.sites[3].as_mut().unwrap().silenced = true;
    let movement = Action::MoveUnit { unit_id: attacker, dest };
    assert!(expand_actions_without_hooks(&state, 0).contains(&movement));
    apply_action_without_hooks(&mut state, 0, movement).unwrap();
    let attack = Action::ChooseMoveAttack { attacker_id: attacker, target: Some(AttackTarget::Site) };
    assert!(expand_actions_without_hooks(&state, 0).contains(&attack));
    apply_action_without_hooks(&mut state, 0, attack).unwrap();
    assert_eq!(state.avatar_of(1).unwrap().life, expected_life - 3);
}

#[test]
fn enemy_can_defend_a_site_before_its_avatar_takes_damage() {
    let mut state = realm();
    state.sites[2] = Some(Site::played(card("Valley"), 1, 2));
    state.sites[3] = Some(Site::played(card("Valley"), 1, 3));
    let attacker = summon_token_at(&mut state, "Beast of Burden", 0, 2, Region::Surface).unwrap();
    let defender =
        summon_token_at(&mut state, "Greater Blood Demon", 1, 3, Region::Surface).unwrap();
    state.turn += 1;
    let life = state.avatar_of(1).unwrap().life;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 2,
        },
    )
    .unwrap();
    assert_eq!(state.avatar_of(1).unwrap().life, life);
    assert!(expand_actions_without_hooks(&state, 0).is_empty());
    let defend = expand_actions_without_hooks(&state, 1)
        .into_iter()
        .find(|&choice| {
            let mut scratch = state.clone();
            apply_action_without_hooks(&mut scratch, 1, choice).is_ok()
                && location(&scratch, defender) == Some(2)
                && location(&scratch, attacker).is_none()
        })
        .expect("defender can move to the site and fight the attacker");
    apply_action_without_hooks(&mut state, 1, defend).unwrap();
    assert_eq!(state.avatar_of(1).unwrap().life, life);
    assert_eq!(state.active_player, 0);
    assert!(state.units[state.unit_index(defender).unwrap()].tapped);
}

#[test]
fn against_multiple_defenders_an_attacker_can_assign_damage_to_each() {
    let mut state = realm();
    state.sites[2] = Some(Site::played(card("Valley"), 1, 2));
    let attacker =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    state.turn += 1;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 2,
        },
    )
    .unwrap();
    let both = expand_actions_without_hooks(&state, 1)
        .into_iter()
        .find(|&choice| {
            let mut scratch = state.clone();
            apply_action_without_hooks(&mut scratch, 1, choice).is_ok()
                && [first, second].iter().all(|&id| {
                    scratch
                        .unit_index(id)
                        .is_some_and(|i| scratch.units[i].tapped)
                })
        })
        .expect("both defenders can be committed together");
    apply_action_without_hooks(&mut state, 1, both).unwrap();
    let split = expand_actions_without_hooks(&state, 0)
        .into_iter()
        .find(|&choice| {
            let mut scratch = state.clone();
            apply_action_without_hooks(&mut scratch, 0, choice).is_ok()
                && location(&scratch, first).is_none()
                && location(&scratch, second).is_none()
        })
        .expect("the attacker can split its power and kill both defenders");
    apply_action_without_hooks(&mut state, 0, split).unwrap();
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    let ai = state.unit_index(attacker).unwrap();
    assert!(
        state.units[ai].damage > 0,
        "defenders strike back simultaneously"
    );
}

#[test]
fn a_move_without_an_attack_offers_interception_and_returns_control_to_the_mover() {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Valley"), 1, 3));
    let mover = summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    state.turn += 1;
    apply_action_without_hooks(&mut state, 0, move_to(mover, 3)).unwrap();
    assert_eq!(state.action_player(), 0);
    assert!(state.pending_intercept().is_none());
    apply_action_without_hooks(&mut state, 0, Action::ChooseMoveAttack { attacker_id: mover, target: None }).unwrap();
    assert_eq!(state.action_player(), 1);
    for enemy in [first, second] {
        let response = Action::Intercept { unit_id: Some(enemy) };
        assert!(expand_actions_without_hooks(&state, 1).contains(&response));
        apply_action_without_hooks(&mut state, 1, response).unwrap();
        assert!(state.units[state.unit_index(enemy).unwrap()].tapped);
        assert!(apply_action_without_hooks(&mut state, 1, response).is_err());
    }
    // All interceptors fight together. The mover divides one strike between them.
    let assign = Action::AllocateDamage { target_id: first, amount: 2 };
    assert!(expand_actions_without_hooks(&state, 0).contains(&assign));
    apply_action_without_hooks(&mut state, 0, assign).unwrap();
    assert!(location(&state, first).is_none() && location(&state, second).is_none());
    assert_eq!(state.units[state.unit_index(mover).unwrap()].damage, 4);
    assert_eq!(location(&state, mover), Some(3));
    assert_eq!(state.active_player, 0);
    assert_eq!(state.action_player(), 0);
    assert!(!state.is_combat_pending());
}

#[test]
fn an_attacked_unit_can_withdraw_when_an_ally_defends() {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Valley"), 1, 3));
    let attacker =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "Beast of Burden", 1, 3, Region::Surface).unwrap();
    state.turn += 1;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: target,
        },
    )
    .unwrap();
    assert!(apply_action_without_hooks(&mut state, 0, Action::EndTurn).is_err());
    let units = cargo_slots(&state, &[defender]);
    apply_action_without_hooks(&mut state, 1, Action::Defend { units }).unwrap();
    assert_eq!(state.action_player(), 1);
    assert!(expand_actions_without_hooks(&state, 1).contains(&Action::StayInFight { stay: false }));
    apply_action_without_hooks(&mut state, 1, Action::StayInFight { stay: false }).unwrap();
    assert!(state.unit_index(defender).is_none());
    assert_eq!(location(&state, target), Some(2));
    assert_eq!(
        state.unit_attack(&state.units[state.unit_index(target).unwrap()]),
        2
    );
    assert_eq!(state.action_player(), 0);
}

fn offer_artifact(state: &mut GameState, name: &str) -> Action {
    state.players[0].hand.clear();
    state.players[0].hand.push(card(name));
    Action::CastArtifact {
        hand_idx: 0,
        sq: state.avatar_of(0).unwrap().sq,
        region: Region::Surface,
    }
}

#[test]
fn mana_source_loss_and_replacement_preserve_amount_spent() {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Sinkhole"), 0, 3));
    state.sites[4] = Some(Site::played(card("Valley"), 0, 4));
    state.sites[8] = Some(Site::played(card("Valley"), 1, 8));
    apply_action_without_hooks(&mut state, 0, Action::EndTurn).unwrap();
    apply_action_without_hooks(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook }).unwrap();
    apply_action_without_hooks(&mut state, 1, Action::EndTurn).unwrap();
    state.phase = Phase::Main;

    let core = offer_artifact(&mut state, "Amethyst Core");
    apply_action_without_hooks(&mut state, 0, core).unwrap();
    let toolbox = offer_artifact(&mut state, "Toolbox");
    assert!(expand_actions_without_hooks(&state, 0).contains(&toolbox));

    let collapse = Action::ActivateSite { sq: 3, target: SiteTarget::Site(8) };
    assert!(expand_actions_without_hooks(&state, 0).contains(&collapse));
    apply_action_without_hooks(&mut state, 0, collapse).unwrap();
    for sq in [3, 8] {
        let rubble = state.sites[sq].unwrap();
        assert!(rubble.is_rubble);
        assert_eq!(rubble.card, card("Rubble"));
    }
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Sinkhole")]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Valley")]);
    assert!(!expand_actions_without_hooks(&state, 0).contains(&toolbox));
    assert_eq!(apply_action_without_hooks(&mut state, 0, toolbox), Err("not enough mana"));

    state.players[0].hand.push(card("Valley"));
    apply_action_without_hooks(&mut state, 0, Action::AvatarPlaySite { hand_idx: 1, sq: 3 }).unwrap();
    let whip = offer_artifact(&mut state, "Bull Whip");
    assert!(!expand_actions_without_hooks(&state, 0).contains(&whip));
    let toolbox = offer_artifact(&mut state, "Toolbox");
    apply_action_without_hooks(&mut state, 0, toolbox).unwrap();
    let core = offer_artifact(&mut state, "Ruby Core");
    assert!(!expand_actions_without_hooks(&state, 0).contains(&core));
}

#[test]
fn mana_from_a_core_follows_control_of_its_bearer() {
    let mut state = realm();
    let avatar = state.avatar_of(0).unwrap().id;
    let core = ground_artifact(&mut state, "Amethyst Core");
    let toolbox = offer_artifact(&mut state, "Toolbox");
    assert!(!expand_actions_without_hooks(&state, 0).contains(&toolbox));

    apply_action_without_hooks(
        &mut state,
        0,
        Action::PickUp {
            unit_id: avatar,
            artifact_id: core,
        },
    )
    .unwrap();
    assert!(expand_actions_without_hooks(&state, 0).contains(&toolbox));

    apply_action_without_hooks(
        &mut state,
        0,
        Action::Drop {
            unit_id: avatar,
            artifact_id: core,
        },
    )
    .unwrap();
    assert!(!expand_actions_without_hooks(&state, 0).contains(&toolbox));
}

#[test]
fn abundance_provides_mana_as_soon_as_the_aura_resolves() {
    let mut state = realm();
    for sq in [2, 3, 4, 7, 8] {
        state.sites[sq as usize] = Some(Site::played(card("Pond"), 0, sq));
    }
    apply_action_without_hooks(&mut state, 0, Action::EndTurn).unwrap();
    apply_action_without_hooks(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook }).unwrap();
    apply_action_without_hooks(&mut state, 1, Action::EndTurn).unwrap();
    state.phase = Phase::Main;

    state.players[0].hand.clear();
    state.players[0].hand.push(card("Abundance"));
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 2,
        },
    )
    .unwrap();
    let whip = offer_artifact(&mut state, "Bull Whip");
    assert!(expand_actions_without_hooks(&state, 0).contains(&whip));
    apply_action_without_hooks(&mut state, 0, whip).unwrap();
}

#[test]
fn pristine_paradise_provides_mana_only_while_empty() {
    let mut state = realm();
    state.sites[2] = Some(Site::played(card("Pristine Paradise"), 0, 2));
    state.sites[3] = Some(Site::played(card("Valley"), 0, 3));
    apply_action_without_hooks(&mut state, 0, Action::EndTurn).unwrap();
    apply_action_without_hooks(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook }).unwrap();
    apply_action_without_hooks(&mut state, 1, Action::EndTurn).unwrap();
    state.phase = Phase::Main;

    let toolbox = offer_artifact(&mut state, "Toolbox");
    assert!(!expand_actions_without_hooks(&state, 0).contains(&toolbox));
    let avatar = state.avatar_of(0).unwrap().id;
    apply_action_without_hooks(&mut state, 0, move_to(avatar, 3)).unwrap();
    let toolbox = offer_artifact(&mut state, "Toolbox");
    assert!(expand_actions_without_hooks(&state, 0).contains(&toolbox));
    apply_action_without_hooks(&mut state, 0, toolbox).unwrap();
}

#[test]
fn sinkhole_offers_its_ability_with_nearby_sites() {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Sinkhole"), 0, 3));
    state.sites[4] = Some(Site::played(card("Valley"), 1, 4));
    let actions = expand_actions_without_hooks(&state, 0).len();
    state.sites[3] = Some(Site::played(card("Valley"), 0, 3));
    assert!(actions > expand_actions_without_hooks(&state, 0).len());
}

#[test]
fn sinkhole_sacrifices_through_protection_while_the_other_sites_ward_prevents_destruction() {
    let mut state = realm();
    let mut source = Site::played(card("Sinkhole"), 0, 3);
    source.ward = true;
    state.sites[3] = Some(source);
    let mut victim = Site::played(card("Valley"), 1, 4);
    victim.ward = true;
    state.sites[4] = Some(victim);
    summon_token_at(&mut state, "Bluecap Knockers", 0, 3, Region::Underground).unwrap();
    apply_action_without_hooks(
        &mut state,
        0,
        Action::ActivateSite { sq: 3, target: SiteTarget::Site(4) },
    )
    .unwrap();
    assert!(state.sites[3].unwrap().is_rubble);
    let protected = state.sites[4].unwrap();
    assert_eq!(protected.card, card("Valley"));
    assert!(!protected.ward);
    assert!(state.players[1].cemetery.is_empty());
}

#[test]
fn sinkhole_rejects_self_and_distant_choices_and_cannot_destroy_bedrock() {
    let mut state = realm();
    state.sites[3] = Some(Site::played(card("Sinkhole"), 0, 3));
    state.sites[4] = Some(Site::played(card("Bedrock"), 1, 4));
    state.sites[17] = Some(Site::played(card("Valley"), 1, 17));
    for target_sq in [3, 17, 253] {
        let invalid = Action::ActivateSite { sq: 3, target: SiteTarget::Site(target_sq) };
        assert!(!expand_actions_without_hooks(&state, 0).contains(&invalid));
        assert!(apply_action_without_hooks(&mut state, 0, invalid).is_err());
        assert!(!state.sites[3].unwrap().is_rubble);
    }
    apply_action_without_hooks(
        &mut state,
        0,
        Action::ActivateSite { sq: 3, target: SiteTarget::Site(4) },
    )
    .unwrap();
    assert_eq!(state.sites[4].unwrap().card, card("Bedrock"));
    assert!(!state.sites[4].unwrap().is_rubble);
}

#[test]
fn a_site_strike_checks_the_sites_ward_and_cannot_deal_a_death_blow() {
    let mut state = realm();
    state.sites[2] = Some(Site::played(card("Valley"), 1, 2));
    let attacker = summon_token_at(&mut state, "Beast of Burden", 0, 2, Region::Surface).unwrap();
    state.turn += 2;
    let defender = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[defender].ward = true;
    let life = state.units[defender].life;
    let attack = Action::AttackSite { attacker_id: attacker, sq: 2 };

    let mut warded = state.clone();
    warded.sites[2].as_mut().unwrap().ward = true;
    apply_action_without_hooks(&mut warded, 0, attack).unwrap();
    assert!(!warded.sites[2].unwrap().ward);
    assert_eq!(warded.units[defender].life, life);
    assert!(warded.units[defender].ward);

    let mut healthy = state.clone();
    apply_action_without_hooks(&mut healthy, 0, attack).unwrap();
    assert_eq!(healthy.units[defender].life, life - 2);
    assert!(healthy.units[defender].ward);

    state.units[defender].deaths_door = true;
    state.units[defender].door_turn = state.turn - 1;
    state.units[defender].life = 0;
    state.units[defender].ward = false;
    apply_action_without_hooks(&mut state, 0, attack).unwrap();
    assert_eq!(state.phase, Phase::Main);
    assert_eq!(state.winner, None);
}

#[test]
fn mass_defense_preserves_allocations_when_search_restores_a_branch() {
    let mut state = realm();
    state.sites[2] = Some(Site::played(card("Valley"), 1, 2));
    let attacker_id =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 2, Region::Surface).unwrap();
    let defenders: Vec<_> = (0..13)
        .map(|_| summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap())
        .collect();
    state.turn += 1;
    let mut scratch = state.clone();
    apply_action_without_hooks(&mut state, 0, Action::AttackSite { attacker_id, sq: 2 }).unwrap();
    let all = expand_actions_without_hooks(&state, 1).into_iter().find(|a| {
        matches!(a, Action::Defend { units } if units.count_ones() == 13)
    }).expect("all defenders can join");
    apply_action_without_hooks(&mut state, 1, all).unwrap();
    let assign = |target_id| Action::AllocateDamage { target_id, amount: 1 };
    for &id in &defenders[..5] {
        apply_action_without_hooks(&mut state, 0, assign(id)).unwrap();
    }
    let choices = expand_actions_without_hooks(&state, 0);
    assert_eq!(choices.len(), 8);
    for &id in &defenders[5..] {
        scratch.clone_from(&state);
        assert_eq!(expand_actions_without_hooks(&scratch, 0), choices);
        apply_action_without_hooks(&mut scratch, 0, assign(id)).unwrap();
        for (index, &defender) in defenders.iter().enumerate() {
            let unit = &scratch.units[scratch.unit_index(defender).unwrap()];
            assert_eq!(unit.damage, i16::from(index < 5 || defender == id));
        }
    }
}

#[test]
fn invalid_seats_have_no_offers_and_cannot_submit_opening_decisions() {
    use sorcery_engine::actions::{direct_combat_actions, expand_actions_into_with};
    use sorcery_engine::engine::apply_action_with;
    use sorcery_engine::StaticScriptRegistry;

    let mut state = game();
    let registry = StaticScriptRegistry::build();
    let before = format!("{state:?}");
    let mut trace = vec![];
    for seat in 2..=u8::MAX {
        let mut out = vec![Action::KeepHand];
        expand_actions_into_with(&state, seat, &registry, &mut out);
        assert!(out.is_empty());
        assert!(direct_combat_actions(&state, seat, &registry).is_empty());
        assert!(apply_action_with::<true, _>(
            &mut state, seat, Action::KeepHand, &registry, &mut trace,
        ).is_err());
    }
    assert!(trace.is_empty());
    assert_eq!(format!("{state:?}"), before);
    #[cfg(feature = "serde")]
    {
        use sorcery_engine::ecs::snapshot;
        let record = snapshot::attempt(&mut state, 0, 255, Action::KeepHand, &registry);
        assert_eq!(record["result"]["variant"], "Refused");
        assert_eq!(record["offers_before"], record["offers"]);
        assert_eq!(record["snapshot"], snapshot::capture(&state));
        assert_eq!(format!("{state:?}"), before);
    }
}

#[test]
fn opening_submission_matches_exact_offers_for_both_seats() {
    let state = game();
    for seat in [0, 1] {
        let offers = state.actions(Player::try_from(seat).unwrap());
        for count in [0, 1, 2, 3, 4, u8::MAX] {
            for packed in 0..512 {
                // All six opening slots, one past the end, and a malformed index.
                let indices = [0, 3, 6].map(|shift| match (packed >> shift) & 7 {
                    7 => u8::MAX,
                    n => n as u8,
                });
                let action = Action::Mulligan { count, indices };
                let mut branch = state.clone();
                let accepted = branch.apply(Player::try_from(seat).unwrap(), action).is_ok();
                assert_eq!(accepted, offers.contains(&action), "{seat} {action:?}");
                if accepted {
                    assert!(branch.apply(Player::try_from(seat).unwrap(), action).is_err());
                    assert!(branch.apply(Player::try_from(seat).unwrap(), Action::KeepHand).is_err());
                    assert_eq!(branch.actions(Player::try_from(1 - seat).unwrap()), state.actions(Player::try_from(1 - seat).unwrap()));
                } else {
                    assert!(!branch.players[seat as usize].kept_hand);
                    assert_eq!(branch.players[seat as usize].hand, state.players[seat as usize].hand);
                }
            }
        }
    }
}
