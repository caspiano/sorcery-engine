use sorcery_engine::engine::CastDeclaration;
use sorcery_engine::engine::OptionalEffect;
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckSpec, DisplaceTarget, apply_action_with,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn realm() -> GameState {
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
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let player = u8::from(matches!(sq, 12 | 13 | 14 | 19));
        let name = if sq < 3 { "Spire" } else { "Valley" };
        *site = Some(Site::played(card(name), player, sq as u8));
    }
    for (p, sq) in [(0, 6), (1, 14)] {
        let slot = state.unit_index(state.players[p].avatar_unit_id).unwrap();
        state.units[slot].sq = sq;
        state.units[slot].region = Region::Surface;
    }
    state
}

fn unit(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = 1;
    id
}

fn artifact(state: &mut GameState, name: &str, player: u8, sq: u8, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        owner: player,
        controller: player,
        card: card(name),
        sq,
        region: Region::Surface,
        carried_by: bearer,
        facing: 0,
        tapped: false,
    });
    id
}

#[track_caller]
fn play(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &StaticScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

fn blessings(trace: &[TraceHit]) -> usize {
    trace
        .iter()
        .filter(|hit| hit.card == card("Book of Blessings") && hit.hook_kind == HookKind::SpellCast)
        .count()
}

fn zap(caster_id: u16, target: u16) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(7),
        target_unit: Some(target),
    }
}

#[test]
fn the_book_wards_a_single_ally_when_gigantism_uses_a_narrower_cast_target() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.gain_mana(0, 8);
    let caster_id = unit(&mut state, "Apprentice Wizard", 0, 6);
    let ally = unit(&mut state, "Bosk Troll", 0, 7);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(caster_id));
    state.players[0].hand.push(card("Gigantism"));

    let action = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(7),
        target_unit: Some(ally),
    };
    let trace = play(&mut state, 0, action, &registry);
    let target = &state.units[state.unit_index(ally).unwrap()];
    assert_eq!(target.temp_power, 6);
    assert_eq!(blessings(&trace), 1);
    assert!(target.ward);
}

#[test]
fn the_book_wards_a_nearby_allied_minion_before_a_native_damage_spell() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[0] = Some(Site::played(card("Forge"), 0, 0));
    state.gain_mana(0, 8);
    let caster_id = unit(&mut state, "Apprentice Wizard", 0, 6);
    let ally = unit(&mut state, "Bosk Troll", 0, 7);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(caster_id));
    state.players[0].hand.push(card("Lash"));
    let action = Action::CastMagic {
        hand_idx: 0, caster_id, target_sq: None, target_unit: Some(ally),
    };
    let trace = play(&mut state, 0, action, &registry);
    assert_eq!(blessings(&trace), 1);
    assert_eq!(state.units[state.unit_index(ally).unwrap()].damage, 0);
}

#[test]
fn a_books_bearer_wards_its_single_allied_zap_target_before_damage() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let caster = unit(&mut state, "Apprentice Wizard", 0, 6);
    let ally = unit(&mut state, "Bosk Troll", 0, 7);
    let evil = unit(&mut state, "Greater Blood Demon", 0, 7);
    let foe = unit(&mut state, "Bosk Troll", 1, 7);
    let avatar = state.players[0].avatar_unit_id;
    artifact(&mut state, "Book of Blessings", 0, 6, Some(caster));
    let omphalos = artifact(&mut state, "Char Omphalos", 0, 6, None);
    state.players[0].hand.extend([card("Zap!"); 5]);

    let trace = play(&mut state, 0, zap(caster, ally), &registry);
    let slot = state.unit_index(ally).unwrap();
    assert_eq!(blessings(&trace), 1);
    assert_eq!(
        (state.units[slot].damage, state.units[slot].ward),
        (0, false)
    );
    let trace = play(&mut state, 0, zap(avatar, ally), &registry);
    assert_eq!(blessings(&trace), 0);
    let trace = play(
        &mut state,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: omphalos,
            target: CastTarget::Magic {
                target_sq: Some(7),
                target_unit: Some(ally),
            },
        },
        &registry,
    );
    assert_eq!(blessings(&trace), 0);
    assert_eq!(state.units[slot].damage, 2);

    let trace = play(&mut state, 0, zap(caster, foe), &registry);
    assert_eq!(blessings(&trace), 0);
    let trace = play(&mut state, 0, zap(caster, evil), &registry);
    assert_eq!(blessings(&trace), 1);
    let evil = &state.units[state.unit_index(evil).unwrap()];
    assert_eq!((evil.damage, evil.ward), (1, false));
}

#[test]
fn book_of_blessings_binds_displaces_declared_minion_and_does_not_ward_other_minions() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let ally = unit(&mut state, "Bosk Troll", 0, 6);
    let other = unit(&mut state, "Bosk Troll", 0, 6);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(avatar));
    state.players[0].hand.push(card("Displace"));
    let trace = play(
        &mut state,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: avatar,
            target: CastTarget::Displace(DisplaceTarget::Minion {
                unit_id: ally,
                at: surface(6),
            }),
        },
        &registry,
    );
    assert_eq!(blessings(&trace), 1);
    assert!(state.units[state.unit_index(ally).unwrap()].ward);
    assert!(!state.units[state.unit_index(other).unwrap()].ward);
    play(
        &mut state,
        0,
        Action::ChooseDestination { dest: surface(12) },
        &registry,
    );
    let ally = &state.units[state.unit_index(ally).unwrap()];
    assert_eq!((ally.sq, ally.ward), (12, true));
}

#[test]
fn book_of_blessings_wards_the_chosen_valor_defender_on_the_other_players_turn() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let attacker = unit(&mut state, "Hellhounds", 0, 12);
    let defender = unit(&mut state, "Common Cottagers", 1, 12);
    let caster = state.players[1].avatar_unit_id;
    artifact(&mut state, "Book of Blessings", 1, 14, Some(caster));
    state.players[1].hand.extend([card("Valor"); 2]);

    play(
        &mut state,
        0,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 12,
        },
        &registry,
    );
    let defense = Action::Defend {
        units: 1 << state.unit_index(defender).unwrap(),
    };
    play(&mut state, 1, defense, &registry);
    let trace = play(
        &mut state,
        1,
        Action::CastResponse { source: CastSource::Hand(0), caster_id: caster, target: ResponseTarget::Defender(defender) },
        &registry,
    );
    assert_eq!(blessings(&trace), 1);
    let slot = state.unit_index(defender).unwrap();
    assert!(state.units[slot].ward);
    play(&mut state, 1, Action::PassDefenseResponses, &registry);
    let slot = state.unit_index(defender).unwrap();
    assert_eq!(
        (state.units[slot].damage, state.units[slot].ward),
        (0, false)
    );
}

#[test]
fn book_of_blessings_triggers_when_chaoswish_casts_a_single_minion_magic_copy() {
    use sorcery_engine::engine::Spellcaster;

    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    for sq in [3, 4] {
        state.sites[usize::from(sq)] = Some(Site::played(card("Aqueduct"), 0, sq));
    }
    let avatar = state.players[0].avatar_unit_id;
    let ally = unit(&mut state, "Bosk Troll", 0, 7);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(avatar));
    artifact(&mut state, "Kythera Mechanism", 0, 6, Some(avatar));
    state.players[0].hand.push(card("Chaoswish"));
    play(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar,
            target_sq: None,
            target_unit: None,
        },
        &registry,
    );
    play(
        &mut state,
        0,
        Action::ChooseCaster {
            caster: Spellcaster::Entity(avatar),
        },
        &registry,
    );
    play(
        &mut state,
        0,
        Action::ChooseRandomOutcome {
            outcome: card("Zap!").0,
        },
        &registry,
    );
    let choose = expand_actions_with(&state, 0, &registry)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ChooseCast {
                declaration: CastDeclaration::New {
                    target: CastTarget::Magic { target_unit: Some(id), .. }, ..
                },
            } if *id == ally)
        })
        .unwrap();
    let trace = play(&mut state, 0, choose, &registry);
    assert_eq!(blessings(&trace), 1);
    let unit = &state.units[state.unit_index(ally).unwrap()];
    assert_eq!((unit.damage, unit.ward), (0, false));
    play(
        &mut state,
        1,
        Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false },
        &registry,
    );
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
}

#[test]
fn book_of_blessings_and_ring_of_morrigan_share_the_declared_cast_order() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let caster = state.players[0].avatar_unit_id;
    let slot = state.unit_index(caster).unwrap();
    state.units[slot].life = 10;
    let ally = unit(&mut state, "Bosk Troll", 0, 7);
    let ring = artifact(&mut state, "Ring of Morrigan", 0, 6, Some(caster));
    let book = artifact(&mut state, "Book of Blessings", 0, 6, Some(caster));
    state.players[0].hand.push(card("Zap!"));
    play(&mut state, 0, zap(caster, ally), &registry);
    for (source_id, life) in [(ring, 11), (book, 10)] {
        let mut branch = state.clone();
        play(
            &mut branch,
            0,
            Action::OrderCastReaction { source_id },
            &registry,
        );
        play(
            &mut branch,
            0,
            Action::ChooseTarget {
                target_id: Some(ally),
            },
            &registry,
        );
        assert_eq!(branch.avatar_of(0).unwrap().life, life);
        let ally = &branch.units[branch.unit_index(ally).unwrap()];
        assert_eq!((ally.damage, ally.ward), (1, false));
        assert_eq!(branch.players[0].cemetery.as_slice(), &[card("Zap!")]);
        assert!(!branch.has_pending_response());
    }
}

fn untargeted(caster_id: u16) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    }
}

#[test]
fn overpower_wards_only_the_allied_minion_accepted_on_resolution() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let caster = state.players[0].avatar_unit_id;
    let first = unit(&mut state, "Bosk Troll", 0, 7);
    let second = unit(&mut state, "Foot Soldier", 0, 8);
    let enemy = unit(&mut state, "Bosk Troll", 1, 9);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(caster));
    state.players[0].hand.push(card("Overpower"));

    assert_eq!(
        blessings(&play(&mut state, 0, untargeted(caster), &registry)),
        0
    );
    assert!(!state.units[state.unit_index(first).unwrap()].ward);
    assert!(!state.units[state.unit_index(second).unwrap()].ward);
    let before = format!("{state:?}");
    for (player, unit_id) in [(1, first), (0, enemy)] {
        assert!(
            apply_action_with::<true, _>(
                &mut state,
                player,
                Action::ChooseUnit { unit_id },
                &registry,
                &mut Vec::new(),
            )
            .is_err()
        );
    }
    assert_eq!(format!("{state:?}"), before);
    let mut branch = state.clone();
    let mut avatar = state.clone();
    for (branch, chosen, unchosen) in [(&mut state, first, second), (&mut branch, second, first)] {
        let action = Action::ChooseUnit { unit_id: chosen };
        #[cfg(feature = "ecs-replay")]
        {
            use sorcery_engine::ecs::snapshot::attempt_for_parity;
            let mut replay = branch.clone();
            let left = attempt_for_parity(branch, 1, 0, action, &registry);
            let right = attempt_for_parity(&mut replay, 1, 0, action, &registry);
            assert_eq!(left, right);
            assert_eq!(left["result"]["variant"], "Advanced");
        }
        #[cfg(not(feature = "ecs-replay"))]
        assert_eq!(blessings(&play(branch, 0, action, &registry)), 1);
        let chosen = &branch.units[branch.unit_index(chosen).unwrap()];
        let unchosen = &branch.units[branch.unit_index(unchosen).unwrap()];
        assert_eq!((chosen.ward, chosen.temp_power), (true, 2));
        assert_eq!((unchosen.ward, unchosen.temp_power), (false, 0));
        assert_eq!(branch.players[0].cemetery.as_slice(), [card("Overpower")]);
    }
    let trace = play(
        &mut avatar,
        0,
        Action::ChooseUnit { unit_id: caster },
        &registry,
    );
    assert_eq!(blessings(&trace), 0);
    assert!(!avatar.units[avatar.unit_index(caster).unwrap()].ward);
}

#[test]
fn cast_book_occurrences_are_held_through_the_morrigan_reaction_before_the_ally_choice() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let caster = state.players[0].avatar_unit_id;
    let ally = unit(&mut state, "Bosk Troll", 0, 7);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(caster));
    artifact(&mut state, "Ring of Morrigan", 0, 6, Some(caster));
    state.players[0].hand.push(card("Overpower"));

    play(&mut state, 0, untargeted(caster), &registry);
    let choices = expand_actions_with(&state, 0, &registry);
    assert!(
        choices
            .iter()
            .all(|action| matches!(action, Action::ChooseTarget { .. }))
    );
    play(
        &mut state,
        0,
        Action::ChooseTarget {
            target_id: Some(ally),
        },
        &registry,
    );
    let slot = state.unit_index(ally).unwrap();
    assert_eq!(state.units[slot].damage, 1);
    assert!(!state.units[slot].ward);
    let trace = play(
        &mut state,
        0,
        Action::ChooseUnit { unit_id: ally },
        &registry,
    );
    assert_eq!(blessings(&trace), 1);
    assert!(state.units[slot].ward);
}

#[test]
fn resolving_warp_faith_and_blink_bind_the_book_to_their_one_accepted_minion() {
    use sorcery_engine::engine::DeckChoice;

    for spell in ["Warp Spasm", "Enduring Faith", "Blink"] {
        let registry = StaticScriptRegistry::build();
        let mut state = realm();
        for sq in [3, 4, 5] {
            state.sites[sq] = Some(Site::played(card("Bonfire"), 0, sq as u8));
        }
        let caster = state.players[0].avatar_unit_id;
        let chosen = unit(&mut state, "Bosk Troll", 0, 7);
        let other = unit(&mut state, "Foot Soldier", 0, 8);
        artifact(&mut state, "Book of Blessings", 0, 6, Some(caster));
        state.players[0].hand.push(card(spell));
        state.players[0].spellbook.push(card("Zap!"));

        assert_eq!(
            blessings(&play(&mut state, 0, untargeted(caster), &registry)),
            0,
            "{spell}"
        );
        let action = match spell {
            "Warp Spasm" => Action::ChooseUnit { unit_id: chosen },
            "Enduring Faith" => Action::ChooseUnit { unit_id: chosen },
            "Blink" => Action::Teleport {
                unit_id: chosen,
                dest: surface(12),
            },
            _ => unreachable!(),
        };
        assert_eq!(
            blessings(&play(&mut state, 0, action, &registry)),
            1,
            "{spell}"
        );
        assert!(
            state.units[state.unit_index(chosen).unwrap()].ward,
            "{spell}"
        );
        assert!(
            !state.units[state.unit_index(other).unwrap()].ward,
            "{spell}"
        );
        if spell == "Blink" {
            assert_eq!(state.units[state.unit_index(chosen).unwrap()].sq, 12);
            play(
                &mut state,
                0,
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
                &registry,
            );
            assert_eq!(state.players[0].hand.as_slice(), [card("Zap!")]);
        }
        assert_eq!(state.players[0].cemetery.as_slice(), [card(spell)]);
        assert!(!state.has_pending_response());
    }
}

#[test]
fn a_cemetery_second_wind_wards_before_the_chosen_step_crosses_fire() {
    use sorcery_engine::grid::{Border, CardinalDirection};

    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[4] = Some(Site::played(card("Arid Desert"), 0, 4));
    let caster = state.players[0].avatar_unit_id;
    let ally = unit(&mut state, "Bosk Troll", 0, 6);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(caster));
    state.players[0].hand.push(card("Wall of Fire"));
    state.players[0].cemetery.push(card("Second Wind"));
    play(
        &mut state,
        0,
        Action::CastBorderAura {
            hand_idx: 0,
            border: Border {
                square: 6,
                direction: CardinalDirection::North,
            },
        },
        &registry,
    );
    play(
        &mut state,
        0,
        Action::CastCemeteryMagic {
            cemetery_idx: 0,
            caster_id: caster,
        },
        &registry,
    );
    let trace = play(
        &mut state,
        0,
        Action::ChooseUnitStep {
            unit_id: ally,
            dest: surface(11),
        },
        &registry,
    );
    let book = trace
        .iter()
        .position(|hit| hit.card == card("Book of Blessings"))
        .unwrap();
    let fire = trace
        .iter()
        .position(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
        .unwrap();
    assert!(book < fire);
    let ally = &state.units[state.unit_index(ally).unwrap()];
    assert_eq!((ally.sq, ally.damage, ally.ward), (11, 0, false));
    assert_eq!(state.players[0].banished.as_slice(), [card("Second Wind")]);
    assert!(!state.has_pending_response());
}

#[test]
fn detonate_wards_a_chosen_allied_minion_and_never_wards_an_artifact_choice() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[5] = Some(Site::played(card("Bonfire"), 0, 5));
    let caster = state.players[0].avatar_unit_id;
    let minion = unit(&mut state, "Bosk Troll", 0, 7);
    let object = artifact(&mut state, "Toolbox", 0, 8, None);
    artifact(&mut state, "Book of Blessings", 0, 6, Some(caster));
    state.players[0].hand.push(card("Detonate"));
    play(&mut state, 0, untargeted(caster), &registry);
    let mut artifact_branch = state.clone();

    let trace = play(
        &mut state,
        0,
        Action::ChooseEntityAt {
            entity_id: minion,
            at: surface(7),
        },
        &registry,
    );
    assert_eq!(blessings(&trace), 1);
    assert!(state.unit_index(minion).is_none());
    let trace = play(
        &mut artifact_branch,
        0,
        Action::ChooseEntityAt {
            entity_id: object,
            at: surface(8),
        },
        &registry,
    );
    assert_eq!(blessings(&trace), 0);
    assert!(!artifact_branch.units[artifact_branch.unit_index(minion).unwrap()].ward);
}
