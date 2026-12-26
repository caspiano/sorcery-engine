use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Element, Thresholds, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{HookKind, TraceHit};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::bit;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let deck = |avatar| DeckSpec {
        avatar: card(avatar),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(avatar), deck("Avatar of Earth")],
        27,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    state.sites[2] = Some(Site::played(card("Valley"), 0, 2));
    state.players[0].hand.push(card("Valley of Delight"));
    state
}

#[test]
fn shifting_sands_reactivates_nearby_controlled_desert_blooms() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    state.players[0].hand[0] = card("Shifting Sands");
    let bloom = card("Desert Bloom");
    state.sites[4] = Some(Site {
        owner: 1,
        ..Site::played(bloom, 0, 4)
    });
    state.sites[7] = Some(Site::played(bloom, 0, 7));
    state.sites[8] = Some(Site::played(bloom, 1, 8));
    state.sites[12] = Some(Site::played(bloom, 0, 12));
    state.sites[9] = Some(Site {
        silenced: true,
        ..Site::played(bloom, 0, 9)
    });
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        &registry,
        &mut trace,
    )
    .unwrap();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::OrderSiteGenesis { sq: 4 },
        &registry,
        &mut trace,
    )
    .unwrap();
    let affinity = |sq: usize| state.sites[sq].unwrap().temporary_affinity;
    let bonus = Thresholds {
        air: 1,
        earth: 1,
        fire: 0,
        water: 1,
    };
    for sq in [4, 7] {
        assert_eq!(affinity(sq), bonus);
    }
    for sq in [8, 9, 12] {
        assert_eq!(affinity(sq), Thresholds::default());
    }
    assert_eq!(
        trace
            .iter()
            .filter(|hit| hit.hook_kind == HookKind::Genesis)
            .map(|hit| hit.card)
            .collect::<Vec<_>>(),
        [card("Shifting Sands"), bloom, bloom],
    );
    apply_action_with::<false, _>(&mut state, 0, Action::EndTurn, &registry, &mut trace)
        .unwrap();
    assert_eq!(
        state.sites[4].unwrap().temporary_affinity,
        Thresholds::default()
    );
}

#[test]
fn desert_genesis_requires_a_nearby_site_and_damages_surface_minions_as_one_batch() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::grid::Region;

    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    state.players[0].hand[0] = card("Arid Desert");
    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
    state.sites[12] = Some(Site::played(card("Valley"), 1, 12));
    let warded = summon_token_at(&mut state, "Field Laborers", 0, 7, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Field Laborers", 1, 7, Region::Surface).unwrap();
    let burrowed =
        summon_token_at(&mut state, "Cave Trolls", 1, 7, Region::Underground).unwrap();
    let at = state.unit_index(warded).unwrap();
    state.units[at].ward = true;
    let avatar = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[avatar].sq = 7;
    let mut trace = Vec::new();
    let mut apply = |state: &mut GameState, player, action| {
        apply_action_with::<true, _>(state, player, action, &registry, &mut trace)
    };
    apply(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 }).unwrap();
    let action = |target_sq| Action::ChooseSiteGenesisTarget {
        source_sq: 3,
        target_sq,
    };
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [action(2), action(3), action(7)]
    );
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry).visible_choices,
        [action(2), action(3), action(7)]
    );
    #[cfg(feature = "ecs-replay")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    assert!(apply(&mut state, 1, action(7)).is_err());
    assert!(apply(&mut state, 0, action(12)).is_err());
    assert!(apply(&mut state, 0, Action::EndTurn).is_err());
    #[cfg(feature = "ecs-replay")]
    assert_eq!(sorcery_engine::ecs::snapshot::capture(&state), before);
    let mut branch = state.clone();
    apply(&mut branch, 0, action(2)).unwrap();
    assert_eq!(branch.units[branch.unit_index(enemy).unwrap()].damage, 0);
    apply(&mut state, 0, action(7)).unwrap();
    assert!(!state.has_pending_response());
    assert!(!state.units[state.unit_index(warded).unwrap()].ward);
    assert_eq!(state.units[state.unit_index(warded).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(enemy).unwrap()].damage, 1);
    assert_eq!(state.units[state.unit_index(burrowed).unwrap()].damage, 0);
    assert_eq!(state.units[avatar].life, 20);
}

#[test]
fn desert_genesis_honors_enemy_site_ward_and_hits_a_non_anchor_surface_portion() {
    use sorcery_engine::ecs::geometry::occupies;
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::grid::{Loc, Region};
    let registry = StaticScriptRegistry::build();
    for controller in [0, 1] {
        let mut state = realm("Avatar of Earth");
        state.players[0].hand[0] = card("Red Desert");
        for sq in [6, 7, 11, 12] {
            state.sites[sq as usize] = Some(Site::played(card("Valley"), controller, sq));
        }
        state.sites[7].as_mut().unwrap().ward = true;
        let giant =
            summon_token_at(&mut state, "Mountain Giant", 1, 6, Region::Surface).unwrap();
        let index = state.unit_index(giant).unwrap();
        assert_eq!(state.units[index].sq, 6);
        assert!(occupies(
            &state,
            &state.units[index],
            Loc {
                sq: 7,
                region: Region::Surface
            }
        ));
        for action in [
            Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
            Action::ChooseSiteGenesisTarget {
                source_sq: 3,
                target_sq: 7,
            },
        ] {
            assert!(expand_actions_with(&state, 0, &registry).contains(&action));
            apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut vec![])
                .unwrap();
        }
        assert_eq!(state.sites[7].unwrap().ward, controller == 0);
        assert_eq!(state.units[index].damage, i16::from(controller == 0));
        assert!(!state.has_pending_response());
    }
}

#[test]
fn rimland_nomads_ignore_desert_genesis_before_ward_but_take_other_damage() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::DamagePrevention;
    use sorcery_engine::grid::Region;

    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    state.players[0].hand[0] = card("Arid Desert");
    state.sites[2] = Some(Site::played(card("Spire"), 0, 2));
    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
    let nomads = summon_token_at(&mut state, "Rimland Nomads", 1, 7, Region::Surface).unwrap();
    let other = summon_token_at(&mut state, "Field Laborers", 1, 7, Region::Surface).unwrap();
    let slot = state.unit_index(nomads).unwrap();
    state.units[slot].ward = true;
    let apply = |state: &mut GameState, action| {
        assert!(expand_actions_with(state, 0, &registry).contains(&action));
        apply_action_with::<false, _>(state, 0, action, &registry, &mut Vec::new()).unwrap();
    };
    apply(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
    apply(
        &mut state,
        Action::ChooseSiteGenesisTarget {
            source_sq: 3,
            target_sq: 7,
        },
    );
    let options = [DamagePrevention::Ward, DamagePrevention::Immunity].map(|effect| {
        Action::ChooseDamagePrevention {
            unit_id: nomads,
            effect,
        }
    });
    assert_eq!(expand_actions_with(&state, 1, &registry), options);
    assert_eq!(state.units[state.unit_index(other).unwrap()].damage, 0);
    let mut spend_ward = state.clone();
    apply_action_with::<false, _>(&mut spend_ward, 1, options[0], &registry, &mut vec![])
        .unwrap();
    assert!(!spend_ward.units[spend_ward.unit_index(nomads).unwrap()].ward);
    assert_eq!(
        spend_ward.units[spend_ward.unit_index(nomads).unwrap()].damage,
        0
    );
    apply_action_with::<false, _>(&mut state, 1, options[1], &registry, &mut vec![]).unwrap();
    assert!(state.units[slot].ward, "Frames");
    assert_eq!(state.units[state.unit_index(other).unwrap()].damage, 1);

    state.players[0].hand.extend([card("Zap!"); 2]);
    let caster_id = state.players[0].avatar_unit_id;
    let zap = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(7),
        target_unit: Some(nomads),
    };
    apply(&mut state, zap);
    assert!(!state.units[slot].ward);
    apply(&mut state, zap);
    assert_eq!(state.units[slot].damage, 1);
}

#[test]
fn shallow_grave_transfers_spells_in_top_order_without_a_draw() {
    let registry = StaticScriptRegistry::build();
    for spells in [
        vec![card("Bone Spear"), card("Zap!"), card("Dispel")],
        vec![card("Bone Spear")],
        vec![],
    ] {
        let mut state = realm("Avatar of Earth");
        state.players[0].hand[0] = card("Shallow Grave");
        state.players[0].spellbook.extend(spells.iter().copied());
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
            &registry,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(
            state.players[0].spellbook.as_slice(),
            &spells[..spells.len().saturating_sub(2)]
        );
        assert!(
            state.players[0]
                .cemetery
                .iter()
                .copied()
                .eq(spells.into_iter().rev().take(2))
        );
        assert!(state.players[0].hand.is_empty());
        assert_eq!(state.phase, Phase::Main);
        assert!(!state.has_pending_response());
    }
}

#[test]
fn redbreast_robin_damages_other_units_here_including_the_avatar() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::grid::Region;

    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    let robin = summon_token_at(&mut state, "Redbreast Robin", 0, 2, Region::Surface).unwrap();
    let neighbour =
        summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let buried = summon_token_at(&mut state, "Cave Trolls", 1, 2, Region::Underground).unwrap();
    let index = state.unit_index(neighbour).unwrap();
    state.units[index].damage = 1;
    let index = state.unit_index(buried).unwrap();
    state.units[index].damage = 2;
    apply_action_with::<false, _>(&mut state, 0, Action::EndTurn, &registry, &mut Vec::new())
        .unwrap();
    assert_eq!(state.avatar_of(0).unwrap().life, 19);
    assert_eq!(state.units[state.unit_index(robin).unwrap()].damage, 0);
    assert!(state.unit_index(neighbour).is_none());
    assert!(state.unit_index(buried).is_some());
}

#[test]
fn hamlet_discount_is_shared_by_action_expansion_and_cast_payment() {
    use sorcery_engine::grid::Region;

    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    state.sites[2] = Some(Site::played(card("Red Desert"), 0, 2));
    state.sites[3] = Some(Site::played(card("Hamlet"), 0, 3));
    state.players[0].hand[0] = card("Pit Vipers");
    assert!(state.pay_mana(0, state.available_mana(0) as u8));
    let cast = |sq| Action::CastMinion {
        hand_idx: 0,
        sq,
        region: Region::Surface,
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast(3)));
    assert!(!expand_actions_with(&state, 0, &registry).contains(&cast(2)));
    let mut silenced = state.clone();
    silenced.sites[3].as_mut().unwrap().silenced = true;
    assert!(!expand_actions_with(&silenced, 0, &registry).contains(&cast(3)));
    assert_eq!(
        apply_action_with::<false, _>(&mut silenced, 0, cast(3), &registry, &mut Vec::new()),
        Err("not enough mana")
    );
    apply_action_with::<false, _>(&mut state, 0, cast(3), &registry, &mut Vec::new()).unwrap();
    assert_eq!(state.available_mana(0), 0);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == card("Pit Vipers") && unit.sq == 3)
    );
}

#[test]
fn shifting_sands_declares_all_genesis_before_waiting_for_deathrites() {
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, summon_token_at};
    use sorcery_engine::grid::Region;

    struct Wards;
    impl ScriptRegistry for Wards {
        fn deathrite(&self, source: CardId) -> Option<HookFn> {
            (source == card("Field Laborers")).then_some(|state: &mut GameState, _: &EffectCtx| {
                state.sites[2].as_mut().unwrap().ward = true;
            })
        }
    }

    let mut branches = [(); 2].map(|()| {
        let mut state = realm("Avatar of Earth");
        state.players[0].hand[0] = card("Shifting Sands");
        state.sites[4] = Some(Site::played(card("Red Desert"), 0, 4));
        state.sites[7] = Some(Site::played(card("Accursed Desert"), 0, 7));
        state.sites[8] = Some(Site::played(card("Desert Bloom"), 0, 8));
        for _ in 0..2 {
            let id = summon_token_at(&mut state, "Field Laborers", 0, 8, Region::Surface).unwrap();
            let index = state.unit_index(id).unwrap();
            state.units[index].damage = 1;
        }
        state
    });
    let casualties = [branches[0].units[2].id, branches[0].units[3].id];
    let sequence = [
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        Action::OrderSiteGenesis { sq: 4 },
        Action::ChooseSiteGenesisTarget {
            source_sq: 4,
            target_sq: 8,
        },
        Action::OrderSiteGenesis { sq: 7 },
        Action::OrderDeathrite {
            unit_id: casualties[0],
        },
    ];
    for (step, action) in sequence.into_iter().enumerate() {
        for state in &branches {
            assert!(expand_actions_with(state, 0, &Wards).contains(&action));
        }
        #[cfg(feature = "ecs-replay")]
        {
            let evidence = branches.each_mut().map(|state| {
                sorcery_engine::ecs::snapshot::attempt_for_parity(state, step, 0, action, &Wards)
            });
            for candidate in &evidence[1..] {
                if let Some(diff) =
                    sorcery_engine::ecs::snapshot::first_difference(&evidence[0], candidate)
                {
                    panic!("{action:?} {diff:?}");
                }
            }
        }
        #[cfg(not(feature = "ecs-replay"))]
        for state in &mut branches {
            apply_action_with::<false, _>(state, 0, action, &Wards, &mut Vec::new()).unwrap();
        }
        if step == 2 {
            for state in &branches {
                assert!(casualties.iter().all(|&id| state.unit_index(id).is_some()));
            }
        }
        if step == 3 {
            for state in &branches {
                assert_eq!(state.sites[8].unwrap().temporary_affinity.earth, 0);
                assert!(!state.sites[2].unwrap().ward);
            }
        }
    }
    for state in branches {
        assert!(!state.has_pending_response());
        assert!(casualties.iter().all(|&id| state.unit_index(id).is_none()));
        assert_eq!(state.sites[8].unwrap().temporary_affinity.earth, 1);
        assert!(!state.sites[2].unwrap().ward);
    }
}

#[test]
fn shifting_sands_waits_through_redirect_prevention_and_a_random_deathrite() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::{DamagePrevention, DamageRedirect};
    use sorcery_engine::grid::Region;
    let registry = StaticScriptRegistry::build();
    let states = [(); 2].map(|()| {
        let mut state = realm("Avatar of Earth");
        state.players[0].hand[0] = card("Shifting Sands");
        state.players[1].hand.extend([card("Valley"), card("Zap!")]);
        state.sites[4] = Some(Site::played(card("Red Desert"), 0, 4));
        state.sites[7] = Some(Site::played(card("Desert Bloom"), 0, 7));
        state.sites[8] = Some(Site::played(card("Valley"), 1, 8));
        state.sites[9] = Some(Site::played(card("Valley"), 1, 9));
        state.sites[17] = Some(Site::played(card("Valley"), 0, 17));
        let pookas = summon_token_at(&mut state, "Pookas", 0, 8, Region::Surface).unwrap();
        let queen = summon_token_at(&mut state, "Queen Guinevere", 1, 8, Region::Surface).unwrap();
        let guard = summon_token_at(&mut state, "Royal Bodyguard", 1, 9, Region::Surface).unwrap();
        summon_token_at(&mut state, "Shield Maidens", 1, 9, Region::Surface).unwrap();
        summon_token_at(&mut state, "Black Cat", 0, 17, Region::Surface).unwrap();
        let slot = state.unit_index(pookas).unwrap();
        state.units[slot].damage = 1;
        let slot = state.unit_index(guard).unwrap();
        state.units[slot].ward = true;
        (state, pookas, queen, guard)
    });
    let [first, replay] = states.map(|(mut state, pookas, queen, guard)| {
        let act = |state: &mut GameState, seat, action| {
            assert!(
                expand_actions_with(state, seat, &registry).contains(&action),
                "{action:?}"
            );
            apply_action_with::<true, _>(state, seat, action, &registry, &mut vec![]).unwrap();
        };
        #[cfg(feature = "ecs-replay")]
        let mut evidence = Vec::<String>::new();
        #[cfg(not(feature = "ecs-replay"))]
        let evidence = Vec::<String>::new();
        let bloom = |state: &GameState| state.sites[7].unwrap().temporary_affinity.earth;
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
        act(&mut state, 0, Action::OrderSiteGenesis { sq: 4 });
        act(
            &mut state,
            0,
            Action::ChooseSiteGenesisTarget {
                source_sq: 4,
                target_sq: 8,
            },
        );
        let redirect = Action::ChooseDamageRedirect {
            from: queen,
            choice: Some(DamageRedirect::Printed { unit_id: guard }),
        };
        assert_eq!(
            expand_actions_with(&state, 1, &registry),
            [
                redirect,
                Action::ChooseDamageRedirect {
                    from: queen,
                    choice: None
                },
            ]
        );
        assert_eq!(bloom(&state), 0);
        #[cfg(feature = "ecs-replay")]
        evidence.push(sorcery_engine::ecs::snapshot::capture_death_parity(&state).to_string());
        act(&mut state, 1, redirect);
        let prevention = Action::ChooseDamagePrevention {
            unit_id: guard,
            effect: DamagePrevention::Reduction,
        };
        assert_eq!(
            expand_actions_with(&state, 1, &registry),
            [
                Action::ChooseDamagePrevention {
                    unit_id: guard,
                    effect: DamagePrevention::Ward
                },
                prevention,
            ]
        );
        assert_eq!(state.units[state.unit_index(pookas).unwrap()].damage, 1);
        assert_eq!(bloom(&state), 0);
        #[cfg(feature = "ecs-replay")]
        evidence.push(sorcery_engine::ecs::snapshot::capture_death_parity(&state).to_string());
        act(&mut state, 1, prevention);
        assert_eq!(state.units[state.unit_index(pookas).unwrap()].damage, 2);
        assert_eq!(bloom(&state), 0);
        act(
            &mut state,
            0,
            Action::ChooseRandomDiscardKind { site: false },
        );
        assert!(state.unit_index(pookas).is_none());
        assert!(state.units[state.unit_index(guard).unwrap()].ward);
        assert_eq!(bloom(&state), 1);
        assert_eq!(state.players[1].cemetery.as_slice(), &[card("Zap!")]);
        assert!(!state.has_pending_response());
        #[cfg(feature = "ecs-replay")]
        evidence.push(sorcery_engine::ecs::snapshot::capture_death_parity(&state).to_string());
        evidence
    });
    assert_eq!(first, replay);
}

#[test]
fn a_replaced_site_does_not_inherit_a_declared_desert_target() {
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, summon_token_at};
    use sorcery_engine::grid::Region;

    struct ReplaceSite;
    impl ScriptRegistry for ReplaceSite {
        fn deathrite(&self, source: CardId) -> Option<HookFn> {
            (source == card("Field Laborers")).then_some(|state: &mut GameState, _: &EffectCtx| {
                let original = state.sites[2].unwrap();
                state.sites[2] = Some(Site {
                    entered_at: original.entered_at + 1,
                    ..original
                });
            })
        }
    }

    let mut state = realm("Avatar of Earth");
    state.players[0].hand[0] = card("Shifting Sands");
    state.sites[2].as_mut().unwrap().entered_at = 20;
    state.sites[4] = Some(Site::played(card("Red Desert"), 0, 4));
    state.sites[7] = Some(Site::played(card("Remote Desert"), 0, 7));
    state.sites[8] = Some(Site::played(card("Valley"), 0, 8));
    let casualty =
        summon_token_at(&mut state, "Field Laborers", 0, 8, Region::Surface).unwrap();
    let index = state.unit_index(casualty).unwrap();
    state.units[index].damage = 1;
    let protected = summon_token_at(&mut state, "Bosk Troll", 1, 2, Region::Surface).unwrap();
    for action in [
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        Action::OrderSiteGenesis { sq: 4 },
        Action::ChooseSiteGenesisTarget {
            source_sq: 4,
            target_sq: 8,
        },
        Action::ChooseSiteGenesisTarget {
            source_sq: 7,
            target_sq: 2,
        },
    ] {
        apply_action_with::<false, _>(&mut state, 0, action, &ReplaceSite, &mut Vec::new())
            .unwrap();
    }
    assert!(state.unit_index(casualty).is_none());
    assert_eq!(state.sites[2].unwrap().entered_at, 21);
    assert_eq!(state.units[state.unit_index(protected).unwrap()].damage, 0);
    assert!(!state.has_pending_response());
}

#[test]
fn valley_of_delight_offers_four_elements_and_preserves_the_choice() {
    let registry = StaticScriptRegistry::build();
    let apply = |state: &mut GameState, player, action, trace: &mut Vec<TraceHit>| {
        apply_action_with::<true, _>(state, player, action, &registry, trace)
    };
    let play = Action::AvatarPlaySite { hand_idx: 0, sq: 3 };
    let choose = |element| Action::ChooseSiteAffinity { sq: 3, element };
    let offers = Element::ALL.map(choose);
    let baseline = Thresholds {
        earth: 1,
        ..Thresholds::default()
    };
    let expected = [
        Thresholds { air: 1, ..baseline },
        Thresholds {
            earth: 2,
            ..baseline
        },
        Thresholds {
            fire: 1,
            ..baseline
        },
        Thresholds {
            water: 1,
            ..baseline
        },
    ];

    let mut state = realm("Avatar of Earth");
    let mut trace = Vec::new();
    assert!(expand_actions_with(&state, 0, &registry).contains(&play));
    apply(&mut state, 0, play, &mut trace).unwrap();
    assert_eq!(
        trace
            .iter()
            .filter(|hit| hit.card == card("Valley of Delight")
                && hit.hook_kind == HookKind::Genesis)
            .count(),
        1
    );
    assert!(state.has_pending_response());
    assert_eq!(state.action_player(), 0);
    assert_eq!(state.thresholds_of(0), baseline);
    assert_eq!(expand_actions_with(&state, 0, &registry), offers);
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    let chooser = 0u8.try_into().unwrap();
    let view = observe_for_policy(&state, chooser, &registry);
    assert_eq!(view.visible_choices, offers);
    assert!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &registry)
            .visible_choices
            .is_empty()
    );
    let mut alternate = state.clone();
    alternate.seed ^= 42;
    alternate.players[1].spellbook.push(card("Bone Spear"));
    state.players[1].spellbook.push(card("Field Laborers"));
    assert_eq!(
        observe_for_policy(&alternate, chooser, &registry),
        observe_for_policy(&state, chooser, &registry)
    );

    for (element, thresholds) in Element::ALL.into_iter().zip(expected) {
        let mut branch = state.clone();
        trace.clear();
        #[cfg(feature = "ecs-replay")]
        let before = sorcery_engine::ecs::snapshot::capture(&branch);
        assert!(apply(&mut branch, 1, choose(element), &mut trace).is_err());
        assert!(
            apply(
                &mut branch,
                0,
                Action::ChooseSiteAffinity { sq: 2, element },
                &mut trace
            )
            .is_err()
        );
        assert!(apply(&mut branch, 0, Action::EndTurn, &mut trace).is_err());
        assert!(trace.is_empty());
        #[cfg(feature = "ecs-replay")]
        assert_eq!(sorcery_engine::ecs::snapshot::capture(&branch), before);
        apply(&mut branch, 0, choose(element), &mut trace).unwrap();
        assert!(!branch.has_pending_response());
        assert_eq!(branch.thresholds_of(0), thresholds);
        assert_eq!(
            branch.terrain_masks().water & bit(3) != 0,
            element == Element::Water
        );
        assert_eq!(
            observe_for_policy(&branch, 1u8.try_into().unwrap(), &registry).sites[3]
                .unwrap()
                .chosen_affinity,
            Some(element)
        );
        assert!(apply(&mut branch, 0, choose(element), &mut trace).is_err());
        apply(&mut branch, 0, Action::EndTurn, &mut trace).unwrap();
        assert_eq!(branch.thresholds_of(0), thresholds);
        assert_eq!(branch.sites[3].unwrap().chosen_affinity, Some(element));
    }
}

#[test]
fn geomancer_rubble_follows_valley_of_delight_choosing_earth() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Geomancer");
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        &registry,
        &mut trace,
    )
    .unwrap();
    assert!(
        expand_actions_with(&state, 0, &registry)
            .iter()
            .all(|a| matches!(a, Action::ChooseSiteAffinity { .. }))
    );
    let mut air = state.clone();
    apply_action_with::<false, _>(
        &mut air,
        0,
        Action::ChooseSiteAffinity {
            sq: 3,
            element: Element::Air,
        },
        &registry,
        &mut trace,
    )
    .unwrap();
    assert!(!air.has_pending_response());

    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::ChooseSiteAffinity {
            sq: 3,
            element: Element::Earth,
        },
        &registry,
        &mut trace,
    )
    .unwrap();
    assert!(state.has_pending_response());
    let rubble = Action::ChooseSquare { sq: Some(1) };
    assert!(expand_actions_with(&state, 0, &registry).contains(&rubble));
    apply_action_with::<true, _>(&mut state, 0, rubble, &registry, &mut trace).unwrap();
    assert!(!state.has_pending_response());
    assert!(state.sites[1].unwrap().is_rubble);
}

#[test]
fn poisoned_well_causes_life_loss_for_nearby_enemy_controlled_sites() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    state.players[0].hand[0] = card("Poisoned Well");
    state.sites[7] = Some(Site {
        controller: 1,
        ..Site::played(card("Valley"), 0, 7)
    });
    state.sites[9] = Some(Site::played(card("Spire"), 1, 9));
    state.sites[8] = Some(Site {
        is_rubble: true,
        ..Site::played(card("Rubble"), 1, 8)
    });
    state.sites[0] = Some(Site::played(card("Steppe"), 1, 0));
    let enemy = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[enemy].ward = true;
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 3 },
        &registry,
        &mut trace,
    )
    .unwrap();
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
    let enemy = state.avatar_of(1).unwrap();
    assert_eq!(enemy.life, 18);
    assert!(enemy.ward);
    assert_eq!(
        trace
            .iter()
            .filter(
                |hit| hit.card == card("Poisoned Well") && hit.hook_kind == HookKind::Genesis
            )
            .count(),
        1
    );
    assert!(!state.has_pending_response());
}
