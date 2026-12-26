use sorcery_engine::engine::CastDeclaration;
use sorcery_engine::engine::OptionalEffect;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, CardType, card_by_name};
use sorcery_engine::ecs::{
    observation::{RandomSelection, observe_for_policy},
};
use sorcery_engine::effects::{HookKind, TraceHit};
use sorcery_engine::engine::{
    Action, CastTarget, Spellcaster, DeckChoice, DeckSpec, apply_action_with,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

const UNTARGETED: CastTarget = CastTarget::Magic {
    target_sq: None,
    target_unit: None,
};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(override_random: bool) -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 4, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(
            card(if sq < 4 { "Spire" } else { "Aqueduct" }),
            0,
            sq as u8,
        ));
    }
    for (player, sq) in [(0, 12), (1, 19)] {
        let avatar = state.players[player].avatar_unit_id;
        let index = state.unit_index(avatar).unwrap();
        state.units[index].sq = sq;
        state.units[index].region = Region::Surface;
    }
    if override_random {
        state.players[0].hand.push(card("Kythera Mechanism"));
        let unit_id = state.players[0].avatar_unit_id;
        act(
            &mut state,
            0,
            Action::CastCarriedArtifact {
                hand_idx: 0,
                unit_id,
            },
        );
    }
    state.players[0].hand.push(card("Chaoswish"));
    state
}

fn play(state: &mut GameState) {
    let caster_id = state.players[0].avatar_unit_id;
    act(
        state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
}

fn act(state: &mut GameState, player: u8, action: Action) -> Vec<TraceHit> {
    let registry = StaticScriptRegistry::build();
    assert!(
        expand_actions_with(state, player, &registry).contains(&action),
        "missing {action:?} for {player}"
    );
    #[cfg(feature = "ecs-replay")]
    if state.has_pending_response() {
        check_rejected_replies(state, player, action, &registry);
    }
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, &registry, &mut trace).unwrap();
    trace
}

// A suspended parent cannot accept a handoff until its child finishes.
// Check the next transition as well as the snapshot to catch hidden cursor changes.
#[cfg(feature = "ecs-replay")]
fn check_rejected_replies(state: &GameState, player: u8, action: Action, registry: &StaticScriptRegistry) {
    use sorcery_engine::ecs::snapshot;

    let before = snapshot::capture(state);
    let offers = expand_actions_with(state, player, registry);
    let mut control = state.clone();
    let expected = snapshot::attempt(&mut control, 0, player, action, registry);
    assert_eq!(expected["result"]["variant"], "Advanced");
    let handoff = Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false };
    let keep = Action::ChooseCast { declaration: CastDeclaration::KeepTargets };
    for (seat, invalid) in [(1 - player, action), (player, handoff), (player, keep)] {
        if seat == player && offers.contains(&invalid) {
            continue;
        }
        let mut branch = state.clone();
        let mut trace = Vec::new();
        assert!(apply_action_with::<true, _>(&mut branch, seat, invalid, registry, &mut trace).is_err(),
            "accepted {invalid:?} from seat {seat} while waiting for {action:?}");
        assert!(trace.is_empty());
        assert_eq!(snapshot::capture(&branch), before, "rejected {invalid:?}");
        assert_eq!(expand_actions_with(&branch, player, registry), offers);
        let actual = snapshot::attempt(&mut branch, 0, player, action, registry);
        assert!(snapshot::first_difference(&expected, &actual).is_none(),
            "rejected {invalid:?} changed subsequent {action:?}");
    }
}

fn cast(target: CastTarget) -> Action {
    Action::ChooseCast {
        declaration: CastDeclaration::New {
            origin: None,
            target,
        },
    }
}

fn roll(name: &str) -> Action {
    Action::ChooseRandomOutcome {
        outcome: card(name).0,
    }
}

fn bind_avatar(state: &mut GameState, player: u8) {
    let id = state.players[usize::from(player)].avatar_unit_id;
    act(
        state,
        player,
        Action::ChooseCaster {
            caster: Spellcaster::Entity(id),
        },
    );
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

#[test]
fn chaoswish_binds_the_caster_before_revealing_a_catalog_spell() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(true);
    let seed = state.seed;
    play(&mut state);
    let offers = expand_actions_with(&state, 0, &registry);
    assert!(
        offers
            .iter()
            .all(|action| matches!(action, Action::ChooseCaster { .. }))
    );
    assert!(state.pending_random_spell().is_none());
    assert!(
        apply_action_with::<false, _>(&mut state, 0, roll("Blink"), &registry, &mut Vec::new())
            .is_err()
    );
    assert_eq!(state.seed, seed);
    bind_avatar(&mut state, 0);

    let own = observe_for_policy(&state, 0u8.try_into().unwrap(), &registry);
    let other = observe_for_policy(&state, 1u8.try_into().unwrap(), &registry);
    assert!(other.random.is_none());
    let random = own.random.unwrap();
    assert_eq!(random.source, card("Chaoswish"));
    assert!(random.options.iter().all(|option| matches!(option.selection, RandomSelection::Spell { card }
        if !card.def().is_token && !matches!(card.def().card_type, CardType::Site | CardType::Avatar))));
    for name in [
        "Chaoswish",
        "Blink",
        "Torshammar Trinket",
        "Drought",
        "Common Cottagers",
    ] {
        assert!(
            random
                .options
                .iter()
                .any(|option| option.action == roll(name))
        );
    }

    act(&mut state, 0, roll("Dodge Roll"));
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.seed, seed);
    assert_eq!(state.pending_random_spell(), Some(card("Dodge Roll")));
    assert!(expand_actions_with(&state, 0, &registry).is_empty());
    assert_eq!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &registry).pending_random_spell,
        Some(card("Dodge Roll"))
    );

    act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: true });
    assert!(state.pending_random_spell().is_none());
    bind_avatar(&mut state, 1);
    assert_eq!(
        state.action_player(),
        0,
        "Kythera controller chooses the other player's result"
    );
    act(&mut state, 0, roll("Arcane Barrage"));
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.available_mana(1), 0);
    assert_eq!(
        expand_actions_with(&state, 1, &registry),
        [cast(CastTarget::MagicWithX { x: 0 })]
    );
    act(&mut state, 1, cast(CastTarget::MagicWithX { x: 0 }));
    assert_eq!(state.available_mana(1), 0);
    act(&mut state, 0, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
    assert!(state.players[1].cemetery.is_empty());
    assert!(!state.has_pending_response());
}

#[test]
fn chaoswish_casts_each_permanent_type_as_a_token_at_no_cost() {
    let registry = StaticScriptRegistry::build();
    for (name, target) in [
        ("Common Cottagers", CastTarget::minion(surface(13))),
        ("Torshammar Trinket", CastTarget::Artifact(surface(13))),
        ("Drought", CastTarget::Aura { anchor_sq: 12 }),
    ] {
        let mut state = realm(true);
        play(&mut state);
        let mana = state.available_mana(0);
        bind_avatar(&mut state, 0);
        act(&mut state, 0, roll(name));
        act(&mut state, 0, cast(target));
        assert_eq!(state.available_mana(0), mana);
        let board = observe_for_policy(&state, 1u8.try_into().unwrap(), &registry);
        let id = card(name);
        assert!(
            board
                .units
                .iter()
                .any(|row| row.card == id && row.copied_token)
                || board
                    .artifacts
                    .iter()
                    .any(|row| row.card == id && row.copied_token)
                || board
                    .auras
                    .iter()
                    .any(|row| row.card == id && row.copied_token)
        );
        act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
        assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
        assert!(state.players[0].hand.is_empty());
    }
}

#[test]
fn nested_chaoswish_waits_for_a_copied_blink_and_returns_to_both_handoffs() {
    let mut state = realm(true);
    play(&mut state);
    bind_avatar(&mut state, 0);
    act(&mut state, 0, roll("Chaoswish"));
    act(&mut state, 0, cast(UNTARGETED));
    bind_avatar(&mut state, 0);
    act(&mut state, 0, roll("Blink"));
    act(&mut state, 0, cast(UNTARGETED));

    let unit_id = state.players[0].avatar_unit_id;
    act(
        &mut state,
        0,
        Action::Teleport {
            unit_id,
            dest: surface(12),
        },
    );
    assert!(state.players[0].cemetery.is_empty());
    let draw = Action::DrawChoice {
        deck: DeckChoice::Spellbook,
    };
    let mut terminal = state.clone();
    act(&mut terminal, 0, draw);
    assert_eq!(terminal.winner, Some(1));
    assert_eq!(
        terminal.players[0].cemetery.as_slice(),
        &[card("Chaoswish")]
    );
    assert!(!terminal.has_pending_response());

    state.players[0].spellbook.push(card("Zap!"));
    act(&mut state, 0, draw);
    assert_eq!(state.pending_random_spell(), Some(card("Blink")));
    act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.pending_random_spell(), Some(card("Chaoswish")));
    act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert!(!state.has_pending_response());
    assert_eq!(state.players[0].hand, [card("Zap!")]);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
}

#[test]
fn chaoswish_uses_the_normal_rng_and_replays_its_selected_spell_after_cloning() {
    let registry = StaticScriptRegistry::build();
    let mut first = realm(false);
    play(&mut first);
    let seed = first.seed;
    let mut second = first.clone();
    for state in [&mut first, &mut second] {
        bind_avatar(state, 0);
        assert_ne!(state.seed, seed);
        let sampled = state.pending_random_spell().unwrap();
        assert!(!sampled.def().is_token);
        assert!(!matches!(
            sampled.def().card_type,
            CardType::Site | CardType::Avatar
        ));
    }
    assert_eq!(first.seed, second.seed);
    assert_eq!(
        first.pending_random_spell(),
        second.pending_random_spell()
    );
    for player in 0..2 {
        assert_eq!(
            expand_actions_with(&first, player, &registry),
            expand_actions_with(&second, player, &registry)
        );
    }
}

#[test]
fn chaoswish_from_a_river_of_flame_casts_and_resolves_the_free_projectile() {
    let mut state = realm(true);
    state.sites[12] = Some(Site::played(card("River of Flame"), 0, 12));
    play(&mut state);
    act(
        &mut state,
        0,
        Action::ChooseCaster {
            caster: Spellcaster::Site(12),
        },
    );
    act(&mut state, 0, roll("Heat Ray"));
    let mana = state.available_mana(0);
    let trace = act(
        &mut state,
        0,
        Action::ChooseCast {
            declaration: CastDeclaration::New {
                origin: Some(surface(12)),
                target: UNTARGETED,
            },
        },
    );
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == card("Heat Ray") && hit.hook_kind == HookKind::Cast)
    );
    assert_eq!(state.available_mana(0), mana);
    let action = expand_actions_with(&state, 0, &StaticScriptRegistry::build())
        .into_iter()
        .find(|action| matches!(action, Action::ChooseDirection { .. }))
        .unwrap();
    act(&mut state, 0, action);
    act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
}

#[test]
fn chaoswish_river_release_the_hounds_waits_for_the_collection_toll_and_summons_at_the_avatar() {
    let mut state = realm(true);
    let hounds = card("Hellhounds");
    state.sites[7] = Some(Site::played(card("River of Flame"), 0, 7));
    state.sites[6] = Some(Site::played(card("Bureau of Occult Control"), 0, 6));
    state.players[0].collection.extend([hounds; 2]);
    play(&mut state);
    act(&mut state, 0, Action::ChooseCaster { caster: Spellcaster::Site(7) });
    act(&mut state, 0, roll("Release the Hounds"));
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::ChooseCast { declaration: CastDeclaration::New { origin: Some(surface(7)), target: UNTARGETED } });
    assert_eq!(state.available_mana(0), mana);
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.units.iter().all(|u| u.card != hounds));
    let registry = StaticScriptRegistry::build();
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    act(&mut state, 0, Action::ChoosePayment { pay: true });
    assert_eq!(state.available_mana(0), mana - 2);
    assert_eq!(state.units.iter().filter(|u| u.card == hounds && u.sq == 12).count(), 2);
    assert!(state.players[0].collection.is_empty());
    act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
}

#[test]
fn free_area_copy_declares_sites_before_handoff() {
    let mut state = realm(true);
    play(&mut state);
    bind_avatar(&mut state, 0);
    act(&mut state, 0, roll("Meteor Shower"));
    let mana = state.available_mana(0);
    act(&mut state, 0, cast(UNTARGETED));
    for sq in [19, 0, 4] {
        act(&mut state, 0, Action::ChooseSquare { sq: Some(sq) });
    }
    assert_eq!(state.avatar_of(1).unwrap().life, 13);
    assert_eq!(state.available_mana(0), mana);
    act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert!(!state.has_pending_response());
}

#[test]
fn chaoswish_can_bind_a_temporary_site_caster_and_copy_disenchant() {
    let mut state = realm(true);
    state.sites[7] = None;
    state.players[0].hand.push(card("Merlin's Tower"));
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 1, sq: 7 });
    let id = state.alloc_id();
    state.auras.push(sorcery_engine::state::Aura {
        id, card: card("Flood"), owner: 1, controller: 1, sq_mask: 1 << 6,
        entered_turn: 3, entered_at: 1, border: None, mesmerism: None,
        animation: None, copied_from: None,
    });
    let bind = Action::ChooseCaster { caster: Spellcaster::Site(7) };
    for expired in [false, true] {
        let mut inactive = state.clone();
        if expired {
            inactive.turn += 1;
        } else {
            inactive.sites[7].as_mut().unwrap().silenced = true;
        }
        play(&mut inactive);
        assert!(!expand_actions_with(&inactive, 0, &StaticScriptRegistry::build()).contains(&bind));
    }
    play(&mut state);
    act(&mut state, 0, bind);
    act(&mut state, 0, roll("Disenchant"));
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::ChooseCast {
        declaration: CastDeclaration::New {
            origin: Some(surface(7)),
            target: CastTarget::Magic { target_sq: Some(6), target_unit: None },
        },
    });
    assert_eq!(state.available_mana(0), mana);
    assert!(state.auras.is_empty());
    act(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Flood")]);
}

#[cfg(feature = "ecs-replay")]
#[test]
fn replay_reads_river_casters_and_writes_site_casters() {
    let caster: Spellcaster = serde_json::from_str(r#"{"River":12}"#).unwrap();
    assert_eq!(caster, Spellcaster::Site(12));
    assert_eq!(serde_json::to_value(caster).unwrap(), serde_json::json!({"Site": 12}));
}

// The fixture has a full, unwrapped surface. Enumerate the Manhattan ball
// independently of the engine's region masks and target expansion.
fn check_two_step_choices(caster: Spellcaster, name: &str, choices: &[Action]) {
    let (center, origin, underground): (u8, _, &[u8]) = match caster {
        Spellcaster::Entity(_) => (12, None, &[]),
        Spellcaster::Site(7) => (7, Some(surface(7)), &[1, 2, 3, 7]),
        Spellcaster::Site(9) if name == "Disenchant" => {
            // River of Flame cannot cast Air Magic even when threshold is waived.
            assert_eq!(choices.len(), 2);
            for copy in [true, false] {
                assert!(choices.contains(&Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: copy }));
            }
            return;
        }
        Spellcaster::Site(9) => (9, Some(surface(9)), &[9]),
        _ => unreachable!(),
    };
    let at = |origin, sq| Action::ChooseCast {
        declaration: CastDeclaration::New {
            origin,
            target: CastTarget::Magic { target_sq: Some(sq), target_unit: None },
        },
    };
    let mut expected = Vec::new();
    for sq in 0u8..20 {
        if (sq % 5).abs_diff(center % 5) + (sq / 5).abs_diff(center / 5) <= 2 {
            expected.push(at(origin, sq));
        }
    }
    for &sq in underground {
        expected.push(at(Some(Loc { sq: center, region: Region::Underground }), sq));
    }
    assert_eq!(choices, expected, "{caster:?} {name}");
}

#[test]
fn every_offered_chaoswish_cast_is_executable_from_its_reveal() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(true);
    state.sites[7] = None;
    state.sites[9] = Some(Site::played(card("River of Flame"), 0, 9));
    state.players[0].hand.push(card("Merlin's Tower"));
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 1, sq: 7 });
    play(&mut state);

    let expected: Vec<_> = sorcery_engine::generated_cards::CARDS.iter()
        .filter(|c| !c.is_token && !matches!(c.card_type, CardType::Site | CardType::Avatar))
        .map(|c| c.id)
        .collect();
    for caster in [
        Spellcaster::Entity(state.players[0].avatar_unit_id),
        Spellcaster::Site(7),
        Spellcaster::Site(9),
    ] {
        let mut bound = state.clone();
        act(&mut bound, 0, Action::ChooseCaster { caster });
        let outcomes = expand_actions_with(&bound, 0, &registry);
        let mut seen = Vec::new();
        let mut casts = 0;
        for outcome in outcomes {
            let Action::ChooseRandomOutcome { outcome: id } = outcome else { panic!("{outcome:?}") };
            seen.push(id);
            let name = CardId(id).def().name;
            let mut revealed = bound.clone();
            apply_action_with::<false, _>(&mut revealed, 0, outcome, &registry, &mut Vec::new()).unwrap();
            let seat = revealed.action_player();
            let choices = expand_actions_with(&revealed, seat, &registry);
            assert!(!choices.is_empty(), "no continuation for {caster:?} {name}");
            if matches!(name, "Disenchant" | "Minor Explosion") {
                check_two_step_choices(caster, name, &choices);
            }
            for (index, choice) in choices.iter().enumerate() {
                assert!(!choices[..index].contains(choice), "duplicate {caster:?} {name} {choice:?}");
            }
            for choice in choices {
                match choice {
                    Action::ChooseCast { .. } => {
                        assert_eq!(seat, 0);
                        casts += 1;
                    }
                    Action::ChooseOptional { effect: OptionalEffect::CopySpell, .. } => assert_eq!(seat, 1),
                    _ => panic!("unexpected continuation for {caster:?} {name}: {choice:?}"),
                }
                let mut branch = revealed.clone();
                apply_action_with::<false, _>(&mut branch, seat, choice, &registry, &mut Vec::new())
                    .unwrap_or_else(|err| panic!("{caster:?} {name} {choice:?}: {err}"));
                if branch.phase != Phase::Over {
                    assert!(!expand_actions_with(&branch, branch.action_player(), &registry).is_empty(),
                        "stalled after {caster:?} {name} {choice:?}");
                }
            }
        }
        assert_eq!(seen, expected);
        assert!(casts > 0);
        eprintln!("{caster:?}: {} results, {casts} casts", seen.len());
    }
}

#[test]
fn chaoswish_defers_handoff_until_stitching_finishes() {
    let mut state = realm(true);
    state.players[1].cemetery.extend([card("Foot Soldier"), card("Bosk Troll")]);
    play(&mut state);
    bind_avatar(&mut state, 0);
    act(&mut state, 0, roll("Stitched Abomination"));
    act(&mut state, 0, cast(CastTarget::minion(surface(13))));
    let unit_id = state.units.iter().find(|u| u.card == card("Stitched Abomination")).unwrap().id;
    for take_first in [false, true] {
        let mut branch = state.clone();
        let registry = StaticScriptRegistry::build();
        for take in [take_first, false] {
            assert_eq!(branch.action_player(), 0);
            assert!(expand_actions_with(&branch, 1, &registry).is_empty());
            #[cfg(feature = "ecs-replay")]
            assert!(sorcery_engine::ecs::snapshot::capture(&branch)["chaoswish"]["prompt"].is_null(),
                "copy offer created before stitching completed");
            act(&mut branch, 0, Action::Stitch { unit_id, card: take.then_some((1, 0)) });
            if !take {
                break;
            }
        }
        #[cfg(feature = "ecs-replay")]
        assert!(sorcery_engine::ecs::snapshot::capture(&branch)["chaoswish"]["prompt"].is_object());
        assert_eq!(branch.action_player(), 1);
        act(&mut branch, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
        assert!(!branch.has_pending_response());
        assert_eq!(branch.players[0].cemetery.as_slice(), [card("Chaoswish")]);
    }
}
