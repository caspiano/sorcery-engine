use sorcery_engine::engine::CastDeclaration;
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckChoice, DeckSpec, apply_action_without_hooks,
    create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(controller: u8, orb_region: Region) -> (GameState, u16, u16) {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        let name = if sq < 4 {
            "Mountain Peaks"
        } else {
            "Active Volcano"
        };
        *slot = Some(Site::played(card(name), 0, sq as u8));
    }
    let caster = state.players[0].avatar_unit_id;
    let idx = state.unit_index(caster).unwrap();
    state.units[idx].sq = 6;
    state.units[idx].region = Region::Surface;
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card("Orb of Ba'al Berith"),
        owner: controller,
        controller,
        sq: 7,
        region: orb_region,
        carried_by: None,
        facing: 0,
        tapped: false,
    });
    (state, caster, id)
}

fn cast(caster_id: u16, target_unit: Option<u16>) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_unit,
        target_sq: None,
    }
}

fn retarget(target_unit: u16, sq: u8) -> Action {
    Action::ChooseCast {
        declaration: CastDeclaration::New {
            origin: None,
            target: CastTarget::Magic {
                target_unit: Some(target_unit),
                target_sq: Some(sq),
            },
        },
    }
}

#[test]
fn enemy_orb_uses_its_location_and_the_spells_controller_chooses_the_new_target() {
    let (mut state, caster, _) = realm(1, Region::Surface);
    let magic = card("Arc Lightning");
    state.players[0].hand.extend([magic, magic, magic]);
    let original =
        summon_token_at(&mut state, "Field Laborers", 1, 5, Region::Surface).unwrap();
    let copy = summon_token_at(&mut state, "Field Laborers", 1, 8, Region::Surface).unwrap();
    let same_zone =
        summon_token_at(&mut state, "Cave Trolls", 1, 7, Region::Underground).unwrap();
    let mana = state.available_mana(0);
    apply_action_without_hooks(&mut state, 0, cast(caster, Some(original))).unwrap();
    let copy_choice = retarget(copy, 8);
    let offers = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(offers.contains(&copy_choice));
    assert_eq!(state.choice_purpose(copy_choice), Some(sorcery_engine::engine::ChoicePurpose::RetargetCopy));
    let wrong_origin = Action::ChooseCast {
        declaration: CastDeclaration::New {
            origin: Some(sorcery_engine::grid::Loc { sq: 8, region: Region::Surface }),
            target: CastTarget::Magic { target_unit: Some(copy), target_sq: Some(8) },
        },
    };
    let frozen = format!("{state:?}");
    assert!(apply_action_without_hooks(&mut state, 0, wrong_origin).is_err());
    assert_eq!(format!("{state:?}"), frozen);
    assert!(!offers.contains(&retarget(original, 5)));
    assert!(!offers.contains(&retarget(same_zone, 7)));
    assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
    let own = observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry);
    assert!(own.visible_choices.contains(&copy_choice));
    assert!(apply_action_without_hooks(&mut state, 1, copy_choice).is_err());
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.unit_index(original).is_some());
    apply_action_without_hooks(&mut state, 0, copy_choice).unwrap();
    assert!(state.unit_index(original).is_none());
    assert!(state.unit_index(copy).is_none());
    assert!(state.unit_index(same_zone).is_some());
    assert_eq!(state.players[0].cemetery.as_slice(), &[magic]);
    assert_eq!(
        state.available_mana(0),
        mana - u16::from(magic.def().cost.unwrap())
    );

    let second = summon_token_at(&mut state, "Field Laborers", 1, 5, Region::Surface).unwrap();
    apply_action_without_hooks(&mut state, 0, cast(caster, Some(second))).unwrap();
    assert!(state.unit_index(second).is_none());
    assert_eq!(state.players[0].cemetery.as_slice(), &[magic, magic]);
    assert!(!state.has_pending_response());

    state.turn += 1;
    let third = summon_token_at(&mut state, "Field Laborers", 1, 5, Region::Surface).unwrap();
    let copy_target =
        summon_token_at(&mut state, "Field Laborers", 1, 8, Region::Surface).unwrap();
    apply_action_without_hooks(&mut state, 0, cast(caster, Some(third))).unwrap();
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&retarget(copy_target, 8)));
    apply_action_without_hooks(&mut state, 0, Action::ChooseCast { declaration: CastDeclaration::KeepTargets }).unwrap();
    assert!(state.unit_index(third).is_none());
    assert!(state.unit_index(copy_target).is_some());
    assert_eq!(state.players[0].cemetery.as_slice(), &[magic, magic, magic]);
}

#[test]
fn orb_copies_paid_x_and_fires_from_the_artifact_before_the_original() {
    let (mut state, caster, _) = realm(0, Region::Surface);
    let magic = card("Arcane Barrage");
    state.players[0].hand.push(magic);
    let target = summon_token_at(&mut state, "Bosk Troll", 1, 12, Region::Surface).unwrap();
    let original = summon_token_at(&mut state, "Bosk Troll", 1, 11, Region::Surface).unwrap();
    let mana = state.available_mana(0);
    let fire = Action::ChooseDirection {
        direction: CardinalDirection::North,
    };
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastMagicWithX {
            hand_idx: 0,
            caster_id: caster,
            x: 2,
        },
    )
    .unwrap();
    assert!(state.players[0].hand.is_empty());
    assert_eq!(state.available_mana(0), mana - 2);
    apply_action_without_hooks(&mut state, 0, fire).unwrap();
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 2);
    assert_eq!(state.units[state.unit_index(original).unwrap()].damage, 0);
    assert!(state.players[0].cemetery.is_empty());
    apply_action_without_hooks(&mut state, 0, fire).unwrap();
    assert_eq!(state.units[state.unit_index(original).unwrap()].damage, 2);
    assert_eq!(state.players[0].cemetery.as_slice(), &[magic]);
    assert!(!state.has_pending_response());
}

#[test]
fn pact_can_sacrifice_an_allied_orb_and_keeps_the_original_while_the_copy_draws() {
    for controller in [0, 1] {
        let (mut state, caster, orb) = realm(controller, Region::Surface);
        let pact = card("Pact with the Devil");
        state.players[0].hand.push(pact);
        state.players[0].spellbook.extend([card("Bone Spear"); 6]);
        let sacrifice = Action::ChooseSacrifice { sacrifice: true };
        let lose_life = Action::ChooseSacrifice { sacrifice: false };
        let start_draw = Action::DeclareDrawSplit { sites: 0 };
        let draw = Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        };
        apply_action_without_hooks(&mut state, 0, cast(caster, None)).unwrap();
        assert_eq!(
            expand_actions_with(&state, 0, &NoopRegistry).contains(&sacrifice),
            controller == 0
        );
        if controller == 0 {
            apply_action_without_hooks(&mut state, 0, sacrifice).unwrap();
            assert!(!state.artifacts.iter().any(|a| a.id == orb));
            assert_eq!(
                state.players[0].cemetery.as_slice(),
                &[card("Orb of Ba'al Berith")]
            );
        } else {
            assert!(apply_action_without_hooks(&mut state, 0, sacrifice).is_err());
            apply_action_without_hooks(&mut state, 0, lose_life).unwrap();
            assert!(state.artifacts.iter().any(|a| a.id == orb));
        }
        apply_action_without_hooks(&mut state, 0, start_draw).unwrap();
        for _ in 0..3 {
            apply_action_without_hooks(&mut state, 0, draw).unwrap();
        }
        assert_eq!(state.players[0].hand.len(), 3);
        assert!(!state.players[0].cemetery.contains(&pact));
        assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&sacrifice));
        apply_action_without_hooks(&mut state, 0, lose_life).unwrap();
        apply_action_without_hooks(&mut state, 0, start_draw).unwrap();
        for _ in 0..3 {
            apply_action_without_hooks(&mut state, 0, draw).unwrap();
        }
        assert_eq!(state.players[0].hand.len(), 6);
        assert_eq!(
            state.players[0]
                .cemetery
                .iter()
                .filter(|&&card| card == pact)
                .count(),
            1
        );
        assert!(!state.has_pending_response());
    }
}

#[test]
fn orb_nearby_does_not_cross_regions() {
    let (mut state, caster, _) = realm(0, Region::Underground);
    let magic = card("Arc Lightning");
    state.players[0].hand.push(magic);
    let target = summon_token_at(&mut state, "Field Laborers", 1, 7, Region::Surface).unwrap();
    apply_action_without_hooks(&mut state, 0, cast(caster, Some(target))).unwrap();
    assert_eq!(state.players[0].cemetery.as_slice(), &[magic]);
    assert!(state.unit_index(target).is_none());
    assert!(!state.has_pending_response());
}

#[test]
fn river_and_orb_keep_separate_caster_identities_on_the_storyline() {
    let (mut state, _, orb) = realm(0, Region::Surface);
    let pact = card("Pact with the Devil");
    let river = card("River of Flame");
    state.sites[6] = Some(Site::played(river, 0, 6));
    state.players[0].hand.push(pact);
    state.players[0].spellbook.extend([card("Bone Spear"); 6]);
    let cast = Action::CastSiteMagic {
        hand_idx: 0,
        sq: 6,
        region: Region::Surface,
        target_sq: None,
    };
    let sacrifice = Action::ChooseSacrifice { sacrifice: true };
    let start_draw = Action::DeclareDrawSplit { sites: 0 };
    let draw = Action::DrawChoice {
        deck: DeckChoice::Spellbook,
    };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&cast));
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    apply_action_without_hooks(&mut state, 0, sacrifice).unwrap();
    assert!(!state.artifacts.iter().any(|a| a.id == orb));
    assert!(!state.sites[6].unwrap().is_rubble);
    apply_action_without_hooks(&mut state, 0, start_draw).unwrap();
    for _ in 0..3 {
        apply_action_without_hooks(&mut state, 0, draw).unwrap();
    }
    assert!(
        state.players[0]
            .cemetery
            .contains(&card("Orb of Ba'al Berith"))
    );
    assert!(!state.players[0].cemetery.contains(&pact));
    apply_action_without_hooks(&mut state, 0, sacrifice).unwrap();
    assert!(state.sites[6].unwrap().is_rubble);
    apply_action_without_hooks(&mut state, 0, start_draw).unwrap();
    for _ in 0..3 {
        apply_action_without_hooks(&mut state, 0, draw).unwrap();
    }
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Orb of Ba'al Berith"), river, pact]
    );
}

#[test]
fn paid_omphalos_magic_can_sacrifice_the_actual_artifact_caster() {
    let (mut state, _, artifact) = realm(0, Region::Surface);
    let pact = card("Pact with the Devil");
    let omphalos = card("Char Omphalos");
    state.artifacts[0].card = omphalos;
    state.players[0].hand.push(pact);
    state.players[0].spellbook.extend([card("Bone Spear"); 3]);
    let cast = Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id: artifact,
        target: CastTarget::Magic {
            target_sq: None,
            target_unit: None,
        },
    };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&cast));
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    apply_action_without_hooks(&mut state, 0, Action::ChooseSacrifice { sacrifice: true }).unwrap();
    assert!(state.artifacts.is_empty());
    assert_eq!(state.players[0].cemetery.as_slice(), &[omphalos]);
    apply_action_without_hooks(&mut state, 0, Action::DeclareDrawSplit { sites: 0 }).unwrap();
    for _ in 0..3 {
        apply_action_without_hooks(
            &mut state,
            0,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        )
        .unwrap();
    }
    assert_eq!(state.players[0].cemetery.as_slice(), &[omphalos, pact]);
}

#[test]
fn deckout_during_the_copy_finalizes_only_the_original_physical_spell() {
    let (mut state, caster, _) = realm(0, Region::Surface);
    let pact = card("Pact with the Devil");
    state.players[0].hand.push(pact);
    apply_action_without_hooks(&mut state, 0, cast(caster, None)).unwrap();
    apply_action_without_hooks(
        &mut state,
        0,
        Action::ChooseSacrifice { sacrifice: false },
    )
    .unwrap();
    apply_action_without_hooks(&mut state, 0, Action::DeclareDrawSplit { sites: 0 }).unwrap();
    apply_action_without_hooks(
        &mut state,
        0,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.players[0].cemetery.as_slice(), &[pact]);
    assert!(!state.has_pending_response());
}

fn attack_ally(state: &mut GameState, ally: u16, at: u8) -> u16 {
    let attacker = summon_token_at(state, "Bosk Troll", 1, at, Region::Surface).unwrap();
    let index = state.unit_index(attacker).unwrap();
    state.units[index].entered_turn = state.turn - 1;
    apply_action_without_hooks(
        state,
        1,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: ally,
        },
    )
    .unwrap();
    attacker
}

fn prepare_dodge_roll(state: &mut GameState, caster_id: u16) {
    state.active_player = 1;
    for sq in [1, 2] {
        state.sites[sq] = Some(Site::played(card("Stream"), 0, sq as u8));
    }
    state.players[0].hand.push(card("Dodge Roll"));
    attack_ally(state, caster_id, 6);
    let cast = Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly };
    assert!(expand_actions_with(state, 0, &NoopRegistry).contains(&cast));
    apply_action_without_hooks(state, 0, cast).unwrap();
}

fn dodge_to(sq: u8) -> Action {
    Action::Evade {
        dest: Some(Loc {
            sq,
            region: Region::Surface,
        }),
    }
}

#[test]
fn orb_dodge_roll_decline_resumes_the_original_and_both_share_the_attacked_ally() {
    let (mut state, caster, orb) = realm(1, Region::Surface);
    let roll = card("Dodge Roll");
    prepare_dodge_roll(&mut state, caster);
    let decline = Action::Evade { dest: None };
    let move_away = dodge_to(7);
    let choices = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(choices.contains(&move_away));
    assert!(choices.contains(&decline));
    assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
    assert!(apply_action_without_hooks(&mut state, 1, decline).is_err());
    assert!(apply_action_without_hooks(&mut state, 0, dodge_to(8)).is_err());
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.players[0].hand.is_empty());
    #[cfg(feature = "ecs-replay")]
    assert_eq!(
        sorcery_engine::ecs::snapshot::capture(&state)["battle"]["response"]["fields"]["spell"]["copy_caster"],
        orb
    );
    #[cfg(not(feature = "ecs-replay"))]
    let _ = orb;

    let mut moved_by_copy = state.clone();
    apply_action_without_hooks(&mut moved_by_copy, 0, move_away).unwrap();
    assert_eq!(moved_by_copy.avatar_of(0).unwrap().sq, 7);
    assert_eq!(moved_by_copy.players[0].cemetery.as_slice(), &[roll]);
    assert!(!moved_by_copy.has_pending_response());

    apply_action_without_hooks(&mut state, 0, decline).unwrap();
    assert_eq!(state.avatar_of(0).unwrap().sq, 6);
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), choices);
    #[cfg(feature = "ecs-replay")]
    assert!(
        sorcery_engine::ecs::snapshot::capture(&state)["battle"]["response"]["fields"]["spell"]
            ["copy_caster"]
            .is_null()
    );
    apply_action_without_hooks(&mut state, 0, move_away).unwrap();
    assert_eq!(state.avatar_of(0).unwrap().sq, 7);
    assert_eq!(state.players[0].cemetery.as_slice(), &[roll]);
    assert!(!state.has_pending_response());
}

#[test]
fn orb_dodge_roll_waits_through_vaults_and_terminal_cleanup_counts_only_the_original() {
    let (mut state, caster, _) = realm(0, Region::Surface);
    state.sites[7] = Some(Site::played(card("Vaults of Zul"), 0, 7));
    prepare_dodge_roll(&mut state, caster);
    apply_action_without_hooks(&mut state, 0, dodge_to(7)).unwrap();
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.avatar_of(0).unwrap().sq, 7);
    let split = Action::DeclareDrawSplit { sites: 3 };
    let draw = Action::DrawChoice {
        deck: DeckChoice::Atlas,
    };
    let mut survives = state.clone();
    survives.players[0].atlas.extend([card("Valley"); 3]);
    apply_action_without_hooks(&mut survives, 0, split).unwrap();
    for _ in 0..3 {
        apply_action_without_hooks(&mut survives, 0, draw).unwrap();
    }
    assert_eq!(
        survives.players[0].cemetery.as_slice(),
        &[card("Dodge Roll")]
    );
    assert!(!survives.has_pending_response());

    apply_action_without_hooks(&mut state, 0, split).unwrap();
    apply_action_without_hooks(&mut state, 0, draw).unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(1));
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Dodge Roll")]);
    assert!(!state.has_pending_response());
}

fn valor_defense(state: &mut GameState) -> (u16, u16) {
    let first = summon_token_at(state, "Common Cottagers", 0, 7, Region::Surface).unwrap();
    let second = summon_token_at(state, "Common Cottagers", 0, 13, Region::Surface).unwrap();
    let attacker = summon_token_at(state, "Bosk Troll", 1, 12, Region::Surface).unwrap();
    for id in [first, second, attacker] {
        let index = state.unit_index(id).unwrap();
        state.units[index].entered_turn = state.turn - 1;
    }
    apply_action_without_hooks(
        state,
        1,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 12,
        },
    )
    .unwrap();
    // Each moving defender arrives before the next defender is chosen.
    apply_action_without_hooks(state, 0, Action::ChooseDefender { unit_id: first }).unwrap();
    assert_eq!(state.units[state.unit_index(first).unwrap()].sq, 12);
    assert_eq!(state.units[state.unit_index(second).unwrap()].sq, 13);
    let units = (1 << state.unit_index(first).unwrap()) | (1 << state.unit_index(second).unwrap());
    apply_action_without_hooks(state, 0, Action::Defend { units }).unwrap();
    (first, second)
}

#[test]
fn orb_valor_buffs_the_same_declared_defender_twice_without_a_retarget_prompt() {
    let (mut state, caster, _) = realm(1, Region::Surface);
    state.active_player = 1;
    for sq in [1, 2] {
        state.sites[sq] = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.players[0].hand.extend([card("Valor"); 2]);
    let (defender_id, other) = valor_defense(&mut state);
    let cast = Action::CastResponse { source: CastSource::Hand(0), caster_id: caster, target: ResponseTarget::Defender(defender_id) };
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    assert_eq!(
        state.units[state.unit_index(defender_id).unwrap()].temp_power,
        8
    );
    assert_eq!(state.units[state.unit_index(other).unwrap()].temp_power, 0);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Valor")]);
    assert!(
        expand_actions_with(&state, 0, &NoopRegistry).contains(&Action::PassDefenseResponses)
    );
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastResponse { source: CastSource::Hand(0), caster_id: caster, target: ResponseTarget::Defender(other) },
    )
    .unwrap();
    assert_eq!(state.units[state.unit_index(other).unwrap()].temp_power, 4);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Valor"); 2]);
}

#[test]
fn orb_valor_uses_the_private_omphalos_origin_instead_of_the_avatar() {
    let (mut state, caster, _) = realm(1, Region::Surface);
    for sq in [1, 2] {
        state.sites[sq] = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    let slot = state.unit_index(caster).unwrap();
    state.units[slot].sq = 19;
    state.players[0].hand.push(card("Algor Omphalos"));
    let holder = state.next_id;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    )
    .unwrap();
    state.players[0].spellbook.push(card("Valor"));
    state.players[1].spellbook.push(card("Bone Spear"));
    apply_action_without_hooks(&mut state, 0, Action::EndTurn).unwrap();
    apply_action_without_hooks(
        &mut state,
        1,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert_eq!(state.private_spell_at(holder, 0, 0), Some(card("Valor")));
    let (defender_id, _) = valor_defense(&mut state);
    let cast = Action::CastResponse { source: CastSource::Private(0), caster_id: holder, target: ResponseTarget::Defender(defender_id) };
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    assert_eq!(
        state.units[state.unit_index(defender_id).unwrap()].temp_power,
        8
    );
    assert_eq!(state.private_spell_at(holder, 0, 0), None);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Valor")]);
}

#[test]
fn orb_dodge_roll_copies_a_held_spell_when_only_the_omphalos_is_nearby() {
    let (mut state, caster, _) = realm(1, Region::Surface);
    for sq in [1, 2] {
        state.sites[sq] = Some(Site::played(card("Stream"), 0, sq as u8));
    }
    let slot = state.unit_index(caster).unwrap();
    state.units[slot].sq = 19;
    state.players[0].hand.push(card("Algor Omphalos"));
    let holder = state.next_id;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    )
    .unwrap();
    let roll = card("Dodge Roll");
    state.players[0].spellbook.push(roll);
    state.players[1].spellbook.push(card("Bone Spear"));
    apply_action_without_hooks(&mut state, 0, Action::EndTurn).unwrap();
    apply_action_without_hooks(
        &mut state,
        1,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert_eq!(state.private_spell_at(holder, 0, 0), Some(roll));
    attack_ally(&mut state, caster, 19);
    let cast = Action::CastResponse { source: CastSource::Private(0), caster_id: holder, target: ResponseTarget::AttackedAlly };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&cast));
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    let decline = Action::Evade { dest: None };
    apply_action_without_hooks(&mut state, 0, decline).unwrap();
    assert_eq!(state.private_spell_at(holder, 0, 0), None);
    assert!(state.players[0].cemetery.is_empty());
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&dodge_to(18)));
    apply_action_without_hooks(&mut state, 0, dodge_to(18)).unwrap();
    assert_eq!(state.players[0].cemetery.as_slice(), &[roll]);
    assert_eq!(state.avatar_of(0).unwrap().sq, 18);
    assert!(!state.has_pending_response());
}

#[cfg(feature = "ecs-replay")]
#[test]
fn orb_replay_records_the_original_controller_and_only_the_copy_retarget() {
    use sorcery_engine::ecs::snapshot::attempt;
    let [first, replay] = [(); 2].map(|()| {
        let (mut state, caster, _) = realm(1, Region::Surface);
        state.players[0].hand.push(card("Arc Lightning"));
        let initial = summon_token_at(&mut state, "Field Laborers", 1, 5, Region::Surface).unwrap();
        let alternate =
            summon_token_at(&mut state, "Field Laborers", 1, 8, Region::Surface).unwrap();
        let action = retarget(alternate, 8);
        let paid = attempt(&mut state, 0, 0, cast(caster, Some(initial)), &NoopRegistry);
        assert_eq!(paid["boundary"], "waiting");
        assert_eq!(state.action_player(), 0);
        assert!(paid["offers"][1].as_array().unwrap().is_empty());
        let refused = attempt(&mut state, 1, 1, action, &NoopRegistry);
        assert_eq!(refused["result"]["variant"], "Refused");
        assert_eq!(refused["offers"], paid["offers"]);
        assert_eq!(refused["snapshot"], paid["snapshot"]);
        let resolved = attempt(&mut state, 2, 0, action, &NoopRegistry);
        assert_eq!(resolved["result"]["variant"], "Advanced");
        assert_eq!(resolved["boundary"], "action");
        assert!(state.unit_index(initial).is_none());
        assert!(state.unit_index(alternate).is_none());
        [paid, refused, resolved]
    });
    assert_eq!(first, replay);
}
