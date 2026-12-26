use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec {
        collection: vec![],
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card_by_name("Spire").unwrap(), 0, sq as u8));
    }
    state.players[0].hand.push(card_by_name("Blink").unwrap());
    state.players[0]
        .spellbook
        .push(card_by_name("Bone Spear").unwrap());
    state
}

#[test]
fn blink_waits_for_ally_and_destination_choice_after_cast() {
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    assert!(
        sorcery_engine::actions::expand_actions_with(&state, 0, &StaticScriptRegistry::build())
            .contains(&Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None
            })
    );
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
        &StaticScriptRegistry::build(),
        &mut vec![],
    )
    .unwrap();
    assert!(state.has_pending_response());
    assert_eq!(state.players[0].spellbook.len(), 1);
}

#[test]
fn blink_stops_at_vaults_then_draws_and_cleans_up_on_deckout() {
    blink_vaults_stop();
}

fn blink_vaults_stop() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::{Loc, Region};
    let mut state = realm_with_driver();
    state.sites[3] = Some(Site::played(card_by_name("Vaults of Zul").unwrap(), 0, 3));
    let avatar = state.players[0].avatar_unit_id;
    let carried = state.alloc_id();
    let start = state.avatar_of(0).unwrap().sq;
    state.artifacts.push(sorcery_engine::state::Artifact {
        id: carried,
        card: card_by_name("Bull Whip").unwrap(),
        owner: 1,
        controller: 0,
        sq: start,
        region: Region::Surface,
        carried_by: Some(avatar),
        tapped: false,
        facing: 0,
    });
    let act = |state: &mut _, action| {
        apply_action_with::<false, _>(
            state,
            0,
            action,
            &StaticScriptRegistry::build(),
            &mut vec![],
        )
        .unwrap()
    };
    act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar,
            target_sq: None,
            target_unit: None,
        },
    );
    let choice = Action::Teleport {
        unit_id: avatar,
        dest: Loc {
            sq: 3,
            region: Region::Surface,
        },
    };
    assert!(expand_actions_with(&state, 0, &StaticScriptRegistry::build()).contains(&choice));
    #[cfg(feature = "ecs-replay")]
    let teleport_prompt = sorcery_engine::ecs::snapshot::capture(&state);
    act(&mut state, choice);
    assert!(state.sites[3].unwrap().vault_claimed);
    #[cfg(feature = "ecs-replay")]
    let waiting = sorcery_engine::ecs::snapshot::capture(&state);
    #[cfg(feature = "ecs-replay")]
    {
        assert!(waiting["blink"]["frame"]["decision"].is_null());
        assert!(!waiting["declared_draw"].is_null());
    }
    for enough_sites in [true, false] {
        let mut branch = state.clone();
        if enough_sites {
            branch.players[0]
                .atlas
                .extend([card_by_name("Valley").unwrap(); 3]);
        }
        act(&mut branch, Action::DeclareDrawSplit { sites: 3 });
        act(
            &mut branch,
            Action::DrawChoice {
                deck: DeckChoice::Atlas,
            },
        );
        if enough_sites {
            for _ in 0..2 {
                act(
                    &mut branch,
                    Action::DrawChoice {
                        deck: DeckChoice::Atlas,
                    },
                );
            }
            assert_eq!(branch.players[0].hand.len(), 3);
            assert_eq!(branch.players[0].spellbook.len(), 1);
            let registry = StaticScriptRegistry::build();
            assert_eq!(
                expand_actions_with(&branch, 0, &registry),
                [DeckChoice::Atlas, DeckChoice::Spellbook].map(|deck| Action::DrawChoice { deck }),
            );
            assert!(expand_actions_with(&branch, 1, &registry).is_empty());
            let viewer = 0u8.try_into().unwrap();
            use sorcery_engine::ecs::observation::{observe, observe_for_policy};
            assert!(observe(&branch, viewer, &registry).visible_choices.is_empty());
            assert_eq!(
                observe_for_policy(&branch, viewer, &registry).visible_choices,
                expand_actions_with(&branch, 0, &registry),
            );
            #[cfg(feature = "ecs-replay")]
            {
                let resumed = sorcery_engine::ecs::snapshot::capture(&branch);
                let root = &waiting["blink"]["frame"]["stack"][0]["id"];
                let previous = &teleport_prompt["blink"]["frame"]["decision"];
                assert_eq!(&previous["owner"], root);
                assert_eq!(&resumed["blink"]["frame"]["decision"]["owner"], root);
                assert_ne!(resumed["blink"]["frame"]["decision"]["id"], previous["id"]);
            }
            act(
                &mut branch,
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
            );
            assert_eq!(branch.players[0].hand.len(), 4);
        } else {
            assert_eq!(branch.phase, Phase::Over);
        }
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [card_by_name("Blink").unwrap()]
        );
        let mut cargo = branch.artifacts.iter().filter(|a| a.id == carried);
        let item = cargo.next().unwrap();
        assert_eq!((item.sq, item.carried_by, item.owner), (3, Some(avatar), 1));
        assert!(cargo.next().is_none());
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn blink_resumes_its_draw_after_deathrite_order() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::cards::CardId;
    use sorcery_engine::effects::{
        EffectCtx, HookFn, ScriptRegistry, SiteMovementHook, deal_damage_simultaneously,
        summon_token_at,
    };
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::{Loc, Region};

    struct Registry;

    impl ScriptRegistry for Registry {
        fn site_movement(&self, site: CardId) -> Option<SiteMovementHook> {
            (site.def().name == "Active Volcano").then_some(|state, site, _, _, to, _| {
                if to.sq == site.sq {
                    let victims: Vec<_> = state
                        .units
                        .iter()
                        .filter(|unit| unit.card.def().name == "Field Laborers")
                        .map(|unit| unit.id)
                        .collect();
                    deal_damage_simultaneously(state, &victims, 5);
                }
            })
        }

        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(|_: &mut GameState, _: &EffectCtx| {})
        }
    }

    let run = || {
        let mut state = realm_with_driver();
        state.sites[3] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, 3));
        let avatar = state.players[0].avatar_unit_id;
        let victims = [10, 11].map(|sq| {
            summon_token_at(&mut state, "Field Laborers", 1, sq, Region::Surface).unwrap()
        });
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar,
            target_sq: None,
            target_unit: None,
        };
        let teleport = Action::Teleport {
            unit_id: avatar,
            dest: Loc {
                sq: 3,
                region: Region::Surface,
            },
        };
        let draw = Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        };
        let orders = victims.map(|unit_id| Action::OrderDeathrite { unit_id });
        let steps = [(0, cast), (0, teleport), (1, orders[0]), (0, draw)];
        let mut history = Vec::new();
        for (index, (player, action)) in steps.into_iter().enumerate() {
            #[cfg(feature = "ecs-replay")]
            {
                let result = sorcery_engine::ecs::snapshot::attempt_for_parity(
                    &mut state,
                    index + 1,
                    player,
                    action,
                    &Registry,
                );
                assert_eq!(
                    result["result"]["variant"], "Advanced",
                    "{}",
                    result["result"]
                );
                history.push(result.to_string());
            }
            #[cfg(not(feature = "ecs-replay"))]
            {
                let mut trace = Vec::new();
                apply_action_with::<true, _>(&mut state, player, action, &Registry, &mut trace)
                    .unwrap();
                let offers = [0, 1].map(|seat| expand_actions_with(&state, seat, &Registry));
                history.push(format!("{trace:?} {offers:?}"));
            }

            if index == 1 {
                assert!(expand_actions_with(&state, 0, &Registry).is_empty());
                assert_eq!(expand_actions_with(&state, 1, &Registry), orders);
                assert_eq!(state.players[0].spellbook.len(), 1);
                #[cfg(feature = "ecs-replay")]
                {
                    let paused = sorcery_engine::ecs::snapshot::capture(&state);
                    assert_eq!(paused["blink"]["stage"]["variant"], "AfterMove");
                    let death = &paused["death_flow"];
                    assert_eq!(death["continuation"]["variant"], "Blink");
                    let driver = &death["frames"]["driver"];
                    let [caller, settlement, wave] = driver["stack"].as_array().unwrap().as_slice() else {
                        panic!("expected Blink's caller, settlement and Deathrite wave");
                    };
                    assert_eq!(caller["payload"]["variant"], "Movement");
                    assert_eq!(caller["slot"]["fields"], settlement["id"]);
                    assert_eq!(wave["payload"]["variant"], "Wave");
                    assert_eq!(driver["decision"]["owner"], wave["id"]);
                }
            } else if index == 2 {
                assert!(expand_actions_with(&state, 0, &Registry).contains(&draw));
                assert!(victims.iter().all(|&unit| state.unit_index(unit).is_none()));
            }
        }
        assert_eq!(state.avatar_of(0).unwrap().sq, 3);
        assert_eq!(state.players[0].hand, [card_by_name("Bone Spear").unwrap()]);
        assert_eq!(
            state.players[0].cemetery.as_slice(),
            &[card_by_name("Blink").unwrap()]
        );
        assert!(!state.has_pending_response());
        history
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);
}

#[test]
fn blink_preserves_allowed_cargo_when_the_destination_bars_a_passenger() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::{Loc, Region};
    use sorcery_engine::state::Artifact;

    let run = || {
        let mut state = realm_with_driver();
        state.sites[4] = Some(Site::played(card_by_name("Gnome Hollows").unwrap(), 1, 4));
        let carrier =
            summon_token_at(&mut state, "Beast of Burden", 0, 3, Region::Surface).unwrap();
        let blocked = summon_token_at(&mut state, "Bosk Troll", 0, 3, Region::Surface).unwrap();
        let travels = summon_token_at(&mut state, "Field Laborers", 0, 3, Region::Surface).unwrap();
        for id in [blocked, travels] {
            let index = state.unit_index(id).unwrap();
            state.units[index].carried_by = Some(carrier);
        }
        let whip = state.alloc_id();
        state.artifacts.push(Artifact {
            id: whip,
            card: card_by_name("Bull Whip").unwrap(),
            owner: 0,
            controller: 0,
            sq: 3,
            region: Region::Surface,
            carried_by: Some(carrier),
            tapped: false,
            facing: 0,
        });
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id: state.players[0].avatar_unit_id,
            target_sq: None,
            target_unit: None,
        };
        let teleport = Action::Teleport {
            unit_id: carrier,
            dest: Loc {
                sq: 4,
                region: Region::Surface,
            },
        };
        let draw = Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        };
        let registry = StaticScriptRegistry::build();
        let mut history = Vec::new();
        for (player, action, expected) in [
            (0, cast, true),
            (1, teleport, false),
            (0, teleport, true),
            (0, draw, true),
        ] {
            #[cfg(feature = "ecs-replay")]
            {
                let step = history.len() + 1;
                let result = sorcery_engine::ecs::snapshot::attempt_for_parity(
                    &mut state, step, player, action, &registry,
                );
                assert_eq!(
                    result["result"]["variant"] == "Advanced",
                    expected,
                    "{}",
                    result["result"]
                );
                history.push(result.to_string());
            }
            #[cfg(not(feature = "ecs-replay"))]
            {
                let mut trace = Vec::new();
                let result =
                    apply_action_with::<true, _>(&mut state, player, action, &registry, &mut trace);
                assert_eq!(result.is_ok(), expected);
                history.push(format!("{result:?} {trace:?}"));
            }
        }
        let row = |id| &state.units[state.unit_index(id).unwrap()];
        assert_eq!(row(carrier).sq, 4);
        assert_eq!((row(blocked).sq, row(blocked).carried_by), (3, None));
        assert_eq!(
            (row(travels).sq, row(travels).carried_by),
            (4, Some(carrier))
        );
        assert_eq!(
            (state.artifacts[0].sq, state.artifacts[0].carried_by),
            (4, Some(carrier))
        );
        assert!(!state.has_pending_response());
        history
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);
}

#[test]
fn blink_can_teleport_a_disabled_immobile_ally_far_from_the_caster() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::cards::Keywords;
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::grid::{Loc, Region};

    let mut state = realm();
    let registry = StaticScriptRegistry::build();
    let caster_id = state.players[0].avatar_unit_id;
    let ally = summon_token_at(&mut state, "Bosk Troll", 0, 11, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Bosk Troll", 1, 11, Region::Surface).unwrap();
    let index = state.unit_index(ally).unwrap();
    state.units[index].disabled = true;
    state.units[index].extra_keywords.0 |= Keywords::IMMOBILE;
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
        &registry,
        &mut Vec::new(),
    )
    .unwrap();

    let dest = Loc {
        sq: 12,
        region: Region::Surface,
    };
    let legal = expand_actions_with(&state, 0, &registry);
    assert!(!legal.contains(&Action::Teleport {
        unit_id: enemy,
        dest
    }));
    assert!(!legal.contains(&Action::Teleport {
        unit_id: ally,
        dest: Loc {
            region: Region::Underground,
            ..dest
        }
    }));
    let teleport = Action::Teleport {
        unit_id: ally,
        dest,
    };
    assert!(legal.contains(&teleport));
    apply_action_with::<false, _>(&mut state, 0, teleport, &registry, &mut Vec::new()).unwrap();
    assert_eq!(state.units[state.unit_index(ally).unwrap()].sq, 12);
    assert!(state.units[state.unit_index(ally).unwrap()].is_disabled());
}

#[test]
fn blink_can_stay_put_and_draw_one_from_the_chosen_pile() {
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::{Loc, Region};
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let sq = state.avatar_of(0).unwrap().sq;
    let act = |state: &mut _, action| {
        apply_action_with::<false, _>(
            state,
            0,
            action,
            &StaticScriptRegistry::build(),
            &mut vec![],
        )
        .unwrap()
    };
    act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar,
            target_sq: None,
            target_unit: None,
        },
    );
    act(
        &mut state,
        Action::Teleport {
            unit_id: avatar,
            dest: Loc {
                sq,
                region: Region::Surface,
            },
        },
    );
    assert_eq!(state.players[0].spellbook.len(), 1);
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    assert_eq!(state.players[0].spellbook.len(), 0);
    assert!(!state.has_pending_response());
}

#[test]
fn blink_reaches_the_cemetery_when_its_own_draw_ends_the_game() {
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::Loc;

    let blink = card_by_name("Blink").unwrap();
    let registry = StaticScriptRegistry::build();
    let mut state = realm_with_driver();
    state.players[0].spellbook.clear();
    let avatar = *state.avatar_of(0).unwrap();
    let mut trace = vec![];
    for action in [
        Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar.id,
            target_sq: None,
            target_unit: None,
        },
        Action::Teleport {
            unit_id: avatar.id,
            dest: Loc {
                sq: avatar.sq,
                region: avatar.region,
            },
        },
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    ] {
        apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut trace).unwrap();
    }
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(1));
    assert_eq!(state.players[0].cemetery.as_slice(), [blink]);
    assert!(!state.has_pending_response());
}

#[test]
fn blink_enters_cemetery_only_after_chains_draw_trigger() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::{Loc, Region};
    use sorcery_engine::state::Artifact;
    let mut state = realm();
    let blink = card_by_name("Blink").unwrap();
    let avatar = state.players[0].avatar_unit_id;
    let a = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    summon_token_at(&mut state, "Bosk Troll", 0, 3, Region::Surface).unwrap();
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 0,
        controller: 0,
        sq: 2,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });
    let sq = state.avatar_of(0).unwrap().sq;
    let act = |state: &mut _, action| {
        apply_action_with::<false, _>(
            state,
            0,
            action,
            &StaticScriptRegistry::build(),
            &mut vec![],
        )
        .unwrap()
    };
    act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar,
            target_sq: None,
            target_unit: None,
        },
    );
    act(
        &mut state,
        Action::Teleport {
            unit_id: avatar,
            dest: Loc {
                sq,
                region: Region::Surface,
            },
        },
    );
    assert!(!state.players[0].cemetery.contains(&blink));
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    assert!(state.has_pending_response());
    assert!(!state.players[0].cemetery.contains(&blink));
    act(&mut state, Action::ChooseUnit { unit_id: a });
    assert!(state.players[0].cemetery.contains(&blink));
    assert!(!state.has_pending_response());
}

#[test]
fn blink_rotates_artifact_cargo_around_a_chosen_nearby_portion() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::ecs::{
        geometry::occupied_squares,
        observation::observe_for_policy,
        query::{View, validate_world},
    };
    use sorcery_engine::effects::{HookKind, summon_token_at};
    use sorcery_engine::engine::{DeckChoice, FootprintRotation};
    use sorcery_engine::grid::{Loc, Region, bit};
    use sorcery_engine::state::Artifact;

    let registry = StaticScriptRegistry::build();
    let card = |name| card_by_name(name).unwrap();
    let surface = |sq| Loc {
        sq,
        region: Region::Surface,
    };
    let mut state = realm_with_driver();
    let caster_id = state.players[0].avatar_unit_id;
    let giant = summon_token_at(&mut state, "Mountain Giant", 0, 6, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Mountain Giant", 1, 6, Region::Surface).unwrap();
    for (name, sq) in [("Fail-not Bow", 6), ("Bull Whip", 12)] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card(name),
            owner: 0,
            controller: 0,
            sq,
            region: Region::Surface,
            carried_by: Some(giant),
            facing: 0,
            tapped: false,
        });
    }
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
        &registry,
        &mut trace,
    )
    .unwrap();
    let choose = |unit_id, from, dest, rotation| Action::TeleportFootprint {
        unit_id,
        from,
        dest,
        rotation,
    };
    let choices = expand_actions_with(&state, 0, &registry);
    for rotation in FootprintRotation::ALL {
        assert!(choices.contains(&choose(giant, surface(7), surface(13), rotation)));
    }
    let clockwise = choose(giant, surface(7), surface(13), FootprintRotation::Clockwise);
    let observed = observe_for_policy(&state, 0u8.try_into().unwrap(), &registry);
    assert!(observed.visible_choices.contains(&clockwise));
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    let before = format!("{state:?}");
    for (player, invalid) in [
        (1, clockwise),
        (
            0,
            choose(enemy, surface(7), surface(13), FootprintRotation::Clockwise),
        ),
        (
            0,
            choose(giant, surface(8), surface(13), FootprintRotation::Clockwise),
        ),
        (
            0,
            choose(giant, surface(7), surface(14), FootprintRotation::Clockwise),
        ),
        (
            0,
            choose(
                giant,
                surface(7),
                Loc {
                    sq: 13,
                    region: Region::Void,
                },
                FootprintRotation::Clockwise,
            ),
        ),
    ] {
        assert!(!expand_actions_with(&state, player, &registry).contains(&invalid));
        assert!(
            apply_action_with::<true, _>(&mut state, player, invalid, &registry, &mut trace)
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }

    apply_action_with::<true, _>(&mut state, 0, clockwise, &registry, &mut trace).unwrap();
    assert_eq!(
        occupied_squares(&state.units[state.unit_index(giant).unwrap()]),
        bit(13) | bit(14) | bit(18) | bit(19)
    );
    for (artifact, square) in state.artifacts.iter().zip([18, 14]) {
        assert_eq!(
            (artifact.sq, artifact.region, artifact.carried_by),
            (square, Region::Surface, Some(giant))
        );
    }
    assert!(validate_world(View::new(&state)).is_ok());
    assert!(trace.iter().any(|entry| entry.hook_kind
        == HookKind::Teleport {
            mover: giant,
            to: surface(13)
        }));
    assert!(state.players[0].hand.is_empty());
    assert!(state.players[0].cemetery.is_empty());
    assert!(
        apply_action_with::<true, _>(&mut state, 0, clockwise, &registry, &mut trace).is_err()
    );
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
        &registry,
        &mut trace,
    )
    .unwrap();
    assert_eq!(state.players[0].hand.as_slice(), [card("Bone Spear")]);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Blink")]);
}

#[test]
fn blink_resolves_the_rotated_wall_arrival_before_offering_its_draw() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::ecs::{
        geometry::occupied_squares,
        query::{View, validate_world},
    };
    use sorcery_engine::effects::HookKind;
    use sorcery_engine::engine::{DeckChoice, FootprintRotation};
    use sorcery_engine::grid::{Border, CardinalDirection, Loc, Region, bit};
    use sorcery_engine::state::Aura;

    let card = |name| card_by_name(name).unwrap();
    let surface = |sq| Loc {
        sq,
        region: Region::Surface,
    };
    let registry = StaticScriptRegistry::build();
    let mut realm = realm_with_driver();
    realm.units[0].card = card("Enchantress");
    let caster_id = realm.players[0].avatar_unit_id;
    let wall = realm.alloc_id();
    realm.auras.push(Aura {
        id: wall,
        card: card("Wall of Fire"),
        owner: 0,
        controller: 0,
        sq_mask: bit(6) | bit(7),
        entered_turn: 1,
        entered_at: 1,
        animation: None,
        copied_from: None,
        mesmerism: None,
        border: Some(Border {
            square: 6,
            direction: CardinalDirection::East,
        }),
    });
    for pit in [false, true] {
        let mut state = realm.clone();
        if pit {
            state.sites[12] = Some(Site::played(card("Bottomless Pit"), 1, 12));
        }
        let mut trace = Vec::new();
        for action in [
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
            Action::AnimateAura {
                aura_id: Some(wall),
            },
            Action::TeleportFootprint {
                unit_id: wall,
                from: surface(6),
                dest: surface(12),
                rotation: FootprintRotation::Clockwise,
            },
        ] {
            assert!(expand_actions_with(&state, 0, &registry).contains(&action));
            apply_action_with::<true, _>(&mut state, 0, action, &registry, &mut trace).unwrap();
        }
        if pit {
            assert!(state.unit_index(wall).is_none());
            assert!(state.auras.is_empty());
            let movement = trace.iter().position(|entry| matches!(entry.hook_kind, HookKind::Teleport { mover, .. } if mover == wall)).unwrap();
            let arrival = trace
                .iter()
                .position(|entry| {
                    entry.card == card("Bottomless Pit")
                        && entry.hook_kind == HookKind::SiteMovement
                })
                .unwrap();
            assert!(movement < arrival);
        } else {
            assert_eq!(
                occupied_squares(&state.units[state.unit_index(wall).unwrap()]),
                bit(7) | bit(12)
            );
            assert_eq!(state.auras[0].sq_mask, bit(7) | bit(12));
            assert_eq!(
                state.auras[0].border,
                Some(Border {
                    square: 12,
                    direction: CardinalDirection::South
                })
            );
        }
        assert!(validate_world(View::new(&state)).is_ok());
        assert!(state.players[0].hand.is_empty());
        assert!(!state.players[0].cemetery.contains(&card("Blink")));
        let draw = Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        };
        assert!(expand_actions_with(&state, 0, &registry).contains(&draw));
        apply_action_with::<true, _>(&mut state, 0, draw, &registry, &mut trace).unwrap();
        assert_eq!(state.players[0].hand.as_slice(), [card("Bone Spear")]);
        assert_eq!(
            state.players[0]
                .cemetery
                .iter()
                .filter(|&&spell| spell == card("Blink"))
                .count(),
            1
        );
    }
}
