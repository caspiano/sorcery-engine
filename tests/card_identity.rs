//! Codex: transform, frog-token, copy and Island Leviathan.

use sorcery_engine::session::Player;
use sorcery_engine::engine::CastSource;
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Elements, Keywords, card_by_name};
use sorcery_engine::ecs::observation::observe;
use sorcery_engine::effects::{HookKind, NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, AttackTarget, DeckSpec, apply_action_without_hooks, apply_action_with, check_state_based,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region, bit};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for sq in 0..8 {
        state.sites[sq] = Some(Site::played(card("Pond"), 0, sq as u8));
    }
    state
}

fn unit(s: &GameState, id: u16) -> &Unit {
    &s.units[s.unit_index(id).unwrap()]
}

#[test]
fn mesmerism_keeps_control_of_an_animated_wall_after_it_expires() {
    animated_wall_control();
}

fn animated_wall_control() {
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::{Border, CardinalDirection};
    use sorcery_engine::StaticScriptRegistry;

    let registry = StaticScriptRegistry::build();
    let act = |state: &mut GameState, player, action| {
        apply_action_with::<false, _>(state, player, action, &registry, &mut vec![])
            .unwrap_or_else(|error| panic!("{action:?}: {error}"));
    };
    let mut state = realm_with_driver();
    state.units[0].card = card("Enchantress");
    state.units[0].sq = 5;
    state.sites[11] = Some(Site::played(card("Valley"), 1, 11));
    let id = state.alloc_id();
    state.auras.push(Aura {
        id,
        card: card("Wall of Brambles"),
        owner: 1,
        controller: 1,
        sq_mask: bit(6) | bit(11),
        entered_turn: 1,
        entered_at: 1,
        border: Some(Border { square: 6, direction: CardinalDirection::North }),
        animation: None,
        copied_from: None,
        mesmerism: None,
    });
    let caster = state.players[0].avatar_unit_id;
    let troll = summon_token_at(&mut state, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    let troll_index = state.unit_index(troll).unwrap();
    state.units[troll_index].entered_turn = 1;
    let enemy = summon_token_at(&mut state, "Foot Soldier", 1, 1, Region::Surface).unwrap();
    state.players[0].hand.extend([card("Shrink"), card("Mesmerism")]);
    state.gain_mana(0, 12);
    let cast = |target| Action::CastMagic {
        hand_idx: 0,
        caster_id: caster,
        target_sq: None,
        target_unit: Some(target),
    };
    act(&mut state, 0, cast(enemy));
    act(&mut state, 0, Action::AnimateAura { aura_id: Some(id) });
    let step = Action::MoveUnit { unit_id: troll, dest: Loc { sq: 11, region: Region::Surface } };
    let mut old_controller = state.clone();
    act(&mut old_controller, 0, step);
    assert_eq!(unit(&old_controller, troll).damage, 2);

    let mut silenced_branch = state.clone();
    let sisters = summon_token_at(&mut silenced_branch, "Sisters of Silence", 1, 7, Region::Surface).unwrap();
    check_state_based(&mut silenced_branch);
    assert!(unit(&silenced_branch, id).silenced);
    let mut restored = silenced_branch.clone();
    sorcery_engine::effects::banish_minion(&mut restored, sisters, false);
    check_state_based(&mut restored);
    assert!(!unit(&restored, id).silenced);
    act(&mut silenced_branch, 0, step);
    act(&mut restored, 0, step);
    assert_eq!(unit(&silenced_branch, troll).damage, 0);
    assert_eq!(unit(&restored, troll).damage, 2);

    act(&mut state, 0, cast(id));
    act(&mut state, 0, Action::AnimateAura { aura_id: None });
    assert_eq!(unit(&state, id).controller, 0);
    let observed = |state: &GameState| observe(state, 0u8.try_into().unwrap(), &registry).auras[0];
    assert_eq!((observed(&state).controller, observed(&state).owner), (Player::P0, Some(Player::P1)));
    act(&mut state, 0, step);
    assert_eq!(unit(&state, troll).damage, 0);

    state.players[1].atlas.push(card("Valley"));
    state.players[0].atlas.push(card("Pond"));
    act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: troll, target: None });
    let pass = Action::Intercept { unit_id: None };
    if expand_actions_with(&state, 1, &registry).contains(&pass) {
        act(&mut state, 1, pass);
    }
    act(&mut state, 0, Action::EndTurn);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Atlas });
    let home = expand_actions_with(&state, 1, &registry).into_iter()
        .find(|action| matches!(action, Action::AvatarPlaySite { .. })).expect("opponent's opening site");
    act(&mut state, 1, home);
    act(&mut state, 1, Action::EndTurn);
    assert!(state.unit_index(id).is_none());
    assert_eq!(state.auras[0].id, id);
    assert_eq!((observed(&state).controller, observed(&state).owner), (Player::P0, Some(Player::P1)));
    state.players[0].hand.push(card("Shrink"));
    act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Atlas });
    act(&mut state, 0, cast(enemy));
    act(&mut state, 0, Action::AnimateAura { aura_id: Some(id) });
    assert_eq!(unit(&state, id).controller, 0);
}

#[test]
fn enchantress_animates_before_hand_and_stolen_dodge_rolls_resolve() {
    use sorcery_engine::ecs::observation::observe_for_policy;
    use sorcery_engine::StaticScriptRegistry;

    let registry = StaticScriptRegistry::build();
    for stolen in [false, true] {
        let [first, replay] = [(); 2].map(|()| {
            let deck = |avatar| DeckSpec {
                avatar: card(avatar),
                spellbook: vec![],
                atlas: vec![],
                collection: vec![],
            };
            let mut state = create_game_in_format(
                [deck("Sorcerer"), deck("Enchantress")],
                1,
                0,
                GameFormat::Constructed,
            );
            state.phase = Phase::Main;
            state.turn = 3;
            for sq in 0..20 {
                state.sites[sq] = Some(Site::played(card("Pond"), u8::from(sq != 6), sq as u8));
            }
            let roll = card("Dodge Roll");
            let spell_owner = if stolen { 0 } else { 1 };
            state.players[spell_owner].hand.push(roll);
            let mut caster_id = state.players[1].avatar_unit_id;
            if stolen {
                state.active_player = 1;
                state.sites[2] = Some(Site::played(card("Spire"), 1, 2));
                state.players[1].hand.push(card("Pith Imp"));
                apply_action_with::<false, _>(
                    &mut state,
                    1,
                    Action::CastMinion {
                        hand_idx: 0,
                        sq: 11,
                        region: Region::Surface,
                    },
                    &registry,
                    &mut Vec::new(),
                )
                .unwrap();
                let imp = state
                    .units
                    .iter_mut()
                    .find(|unit| unit.card == card("Pith Imp"))
                    .unwrap();
                imp.extra_keywords.0 |= Keywords::SPELLCASTER;
                caster_id = imp.id;
                state.active_player = 0;
            }

            let aura_id = state.alloc_id();
            let footprint = bit(11) | bit(12) | bit(16) | bit(17);
            state.auras.push(Aura {
                mesmerism: None,
                animation: None,
                copied_from: None,
                owner: 0,
                id: aura_id,
                card: card("Flood"),
                controller: 0,
                sq_mask: footprint,
                entered_turn: 1,
                entered_at: 0,
                border: None,
            });
            let attacker =
                summon_token_at(&mut state, "Hellhounds", 0, 6, Region::Surface).unwrap();
            let target =
                summon_token_at(&mut state, "Foot Soldier", 1, 6, Region::Surface).unwrap();
            let index = state.unit_index(attacker).unwrap();
            state.units[index].entered_turn = 1;
            let mut records = Vec::new();
            let mut act = |state: &mut GameState, player, action| {
                #[cfg(feature = "serde")]
                {
                    let record = sorcery_engine::ecs::snapshot::attempt_for_parity(
                        state,
                        records.len() + 1,
                        player,
                        action,
                        &registry,
                    );
                    assert_eq!(
                        record["result"]["variant"], "Advanced",
                        "{action:?}: {}",
                        record["result"]
                    );
                    records.push(record.to_string());
                }
                #[cfg(not(feature = "serde"))]
                {
                    let mut trace = Vec::new();
                    apply_action_with::<true, _>(state, player, action, &registry, &mut trace)
                        .unwrap();
                    records.push(format!(
                        "{:?} {:?}",
                        trace,
                        expand_actions_with(state, player, &registry)
                    ));
                }
            };
            act(
                &mut state,
                0,
                Action::AttackUnit {
                    attacker_id: attacker,
                    target_id: target,
                },
            );
            let cast = Action::CastResponse {
                source: if stolen { CastSource::Stolen(0) } else { CastSource::Hand(0) },
                caster_id,
                target: ResponseTarget::AttackedAlly,
            };
            assert!(expand_actions_with(&state, 1, &registry).contains(&cast));
            act(&mut state, 1, cast);

            let attack = (
                attacker,
                AttackTarget::Unit(target),
                Loc {
                    sq: 6,
                    region: Region::Surface,
                },
            );
            let decline = Action::AnimateAura { aura_id: None };
            let animate = Action::AnimateAura {
                aura_id: Some(aura_id),
            };
            let to = Loc {
                sq: 7,
                region: Region::Surface,
            };
            let dodge = Action::Evade { dest: Some(to) };
            assert_eq!(state.pending_attack(), Some(attack));
            assert_eq!(state.action_player(), 1);
            assert_eq!(unit(&state, target).sq, 6);
            assert!(!state.players[spell_owner].hand.contains(&roll));
            assert!(!state.players[spell_owner].cemetery.contains(&roll));
            assert_eq!(
                expand_actions_with(&state, 1, &registry),
                [decline, animate]
            );
            assert!(expand_actions_with(&state, 0, &registry).is_empty());
            assert_eq!(
                observe_for_policy(&state, 1u8.try_into().unwrap(), &registry).visible_choices,
                [decline, animate]
            );
            let before = format!("{state:?}");
            for (player, refused) in [
                (0, animate),
                (1, cast),
                (1, dodge),
                (1, Action::AnimateAura { aura_id: Some(999) }),
            ] {
                assert!(
                    apply_action_with::<false, _>(
                        &mut state,
                        player,
                        refused,
                        &registry,
                        &mut Vec::new()
                    )
                    .is_err()
                );
            }
            assert_eq!(format!("{state:?}"), before);

            let mut declined = state.clone();
            apply_action_with::<false, _>(&mut declined, 1, decline, &registry, &mut Vec::new())
                .unwrap();
            assert!(declined.unit_index(aura_id).is_none());
            assert_eq!(declined.pending_attack(), Some(attack));
            assert!(expand_actions_with(&declined, 1, &registry).contains(&dodge));
            apply_action_with::<false, _>(&mut declined, 1, dodge, &registry, &mut Vec::new())
                .unwrap();
            assert_eq!(declined.players[spell_owner].cemetery.as_slice(), [roll]);

            act(&mut state, 1, animate);
            let aura_unit = unit(&state, aura_id);
            assert_eq!(
                (aura_unit.card, aura_unit.owner, aura_unit.controller),
                (card("Flood"), 0, 0)
            );
            assert_eq!(state.auras[0].sq_mask, footprint);
            assert_eq!(state.pending_attack(), Some(attack));
            assert!(state.players[spell_owner].cemetery.is_empty());
            assert!(expand_actions_with(&state, 1, &registry).contains(&dodge));
            act(&mut state, 1, dodge);
            assert_eq!(
                (unit(&state, target).sq, unit(&state, target).damage),
                (7, 0)
            );
            assert_eq!(state.players[spell_owner].cemetery.as_slice(), [roll]);
            assert!(state.players[1 - spell_owner].cemetery.is_empty());
            assert!(!state.has_pending_response());
            assert!(apply_action_without_hooks(&mut state, 1, dodge).is_err());
            assert_eq!(state.players[spell_owner].cemetery.as_slice(), [roll]);
            records
        });
        assert_eq!(first, replay);
    }
}

#[test]
fn pollimorph_replaces_the_physical_card_without_reentering() {
    let mut state = realm();
    let caster = state.players[0].avatar_unit_id;
    let sq = unit(&state, caster).sq;
    let old = card("Kettletop Leprechaun");
    let spell = card("Pollimorph");
    let id = summon_token_at(&mut state, "Kettletop Leprechaun", 0, sq, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    let target = &mut state.units[slot];
    target.owner = 1;
    target.entered_turn = 1;
    target.tapped = true;
    target.stealth = true;
    target.ward = true;
    target.damage = 1;
    target.power_mod = 3;
    target.temp_keywords = Keywords(Keywords::AIRBORNE);
    let cargo = state.alloc_id();
    state.artifacts.push(Artifact {
        id: cargo,
        card: card("Bull Whip"),
        owner: 1,
        controller: 0,
        sq,
        region: Region::Surface,
        carried_by: Some(id),
        tapped: false,
        facing: 0,
    });
    state.players[0].hand.push(spell);
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id: caster,
        target_sq: None,
        target_unit: Some(id),
    };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&cast));
    let mut trace = vec![];
    apply_action_with::<true, _>(&mut state, 0, cast, &NoopRegistry, &mut trace).unwrap();

    let frog = unit(&state, id);
    assert_eq!(frog.card, card("Frog (Blue)"));
    assert_eq!(frog.physical_card(), frog.card);
    assert_eq!(frog.card.def().elements.0, Elements::WATER);
    assert_eq!(
        (frog.owner, frog.controller, frog.entered_turn, frog.damage),
        (1, 0, 1, 1)
    );
    assert!(frog.tapped && frog.stealth && frog.ward);
    assert!(state.unit_keywords(frog).has(Keywords::SUBMERGE));
    assert!(state.unit_keywords(frog).has(Keywords::AIRBORNE));
    assert_eq!(state.artifacts[0].carried_by, Some(id));
    assert_eq!(state.players[1].banished, [old]);
    assert!(state.players[1].cemetery.is_empty());
    assert!(
        trace
            .iter()
            .all(|event| !matches!(event.hook_kind, HookKind::Genesis | HookKind::Deathrite))
    );
}

#[test]
fn pollimorph_chooses_one_occupied_location_of_an_oversized_minion() {
    let mut state = realm();
    state.sites[8] = Some(Site::played(card("Pond"), 1, 8));
    let caster = state.players[0].avatar_unit_id;
    let anchor = unit(&state, caster).sq;
    let giant = summon_token_at(&mut state, "Mountain Giant", 1, anchor, Region::Surface).unwrap();
    let artifact_id = state.alloc_id();
    state.artifacts.push(Artifact {
        id: artifact_id,
        card: card("Fail-not Bow"),
        sq: anchor + 6,
        region: Region::Surface,
        owner: 1,
        controller: 1,
        carried_by: Some(giant),
        tapped: false,
        facing: 0,
    });
    state.players[0].hand.push(card("Pollimorph"));
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id: caster,
        target_sq: None,
        target_unit: Some(giant),
    };
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    assert_eq!(unit(&state, giant).card, card("Mountain Giant"));
    let locations =
        sorcery_engine::ecs::geometry::locations(&state, unit(&state, giant)).collect::<Vec<_>>();
    assert_eq!(locations.len(), 4);
    let choices = locations
        .iter()
        .map(|&dest| Action::ChooseDestination { dest })
        .collect::<Vec<_>>();
    assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), choices);
    let bad = Action::ChooseDestination {
        dest: Loc {
            sq: anchor,
            region: Region::Underground,
        },
    };
    assert!(apply_action_without_hooks(&mut state, 0, bad).is_err());
    assert!(apply_action_without_hooks(&mut state, 1, choices[1]).is_err());
    let mut keep_anchor = state.clone();
    apply_action_without_hooks(&mut keep_anchor, 0, choices[0]).unwrap();
    assert_eq!(keep_anchor.artifacts[0].carried_by, None);
    assert_eq!(keep_anchor.artifacts[0].sq, anchor + 6);
    let dest = locations.last().unwrap();
    apply_action_without_hooks(&mut state, 0, *choices.last().unwrap()).unwrap();
    assert_eq!(state.artifacts[0].carried_by, Some(giant));
    let frog = unit(&state, giant);
    assert_eq!(frog.card, card("Frog (Blue)"));
    assert_eq!(
        sorcery_engine::ecs::geometry::locations(&state, frog).collect::<Vec<_>>(),
        [*dest]
    );
    assert_eq!(state.players[1].banished, [card("Mountain Giant")]);
    assert!(!state.has_pending_response());
}

#[test]
fn simulacrum_copies_printed_form_and_genesis_then_reverts_in_the_cemetery() {
    let mut state = realm();
    let cast = Action::CastMinion {
        hand_idx: 0,
        sq: 0,
        region: Region::Surface,
    };
    let source = summon_token_at(&mut state, "Apprentice Wizard", 1, 0, Region::Surface).unwrap();
    let source_slot = state.unit_index(source).unwrap();
    state.units[source_slot].temp_power = 3;
    state.units[source_slot].tapped = true;
    state.units[source_slot].ward = true;
    let simulacrum = card("Selfsame Simulacrum");
    let drawn = card("Zap!");
    state.players[0].hand.push(simulacrum);
    state.players[0].spellbook.push(drawn);
    apply_action_without_hooks(&mut state, 0, cast).unwrap();

    let choose = Action::ChooseEntity { entity_id: Some(source) };
    let pass = Action::ChooseEntity { entity_id: None };
    assert_eq!(
        observe(&state, 0u8.try_into().unwrap(), &NoopRegistry).visible_choices,
        [pass, choose]
    );
    assert!(
        observe(&state, 1u8.try_into().unwrap(), &NoopRegistry)
            .visible_choices
            .is_empty()
    );
    let before = format!("{state:?}");
    assert!(apply_action_without_hooks(&mut state, 1, choose).is_err());
    assert!(apply_action_without_hooks(&mut state, 0, Action::ChooseEntity { entity_id: Some(0) }).is_err());
    assert_eq!(format!("{state:?}"), before);

    let mut declined = state.clone();
    apply_action_without_hooks(&mut declined, 0, pass).unwrap();
    assert_eq!(declined.units.last().unwrap().card, simulacrum);
    let mut trace = vec![];
    apply_action_with::<true, _>(&mut state, 0, choose, &NoopRegistry, &mut trace).unwrap();
    let copied = *state.units.last().unwrap();
    assert_eq!(copied.card, card("Apprentice Wizard"));
    assert_eq!(copied.physical_card(), simulacrum);
    assert!(!copied.ward && !copied.tapped);
    assert_eq!(
        (copied.owner, copied.controller, copied.temp_power),
        (0, 0, 0)
    );
    assert_eq!(state.players[0].hand, [drawn]);
    assert!(
        trace
            .iter()
            .any(|event| event.hook_kind == HookKind::Genesis && event.card == copied.card)
    );
    let index = state.unit_index(copied.id).unwrap();
    state.units[index].damage = 10;
    check_state_based(&mut state);
    assert_eq!(state.players[0].cemetery.as_slice(), [simulacrum]);
    assert!(state.unit_index(source).is_some());
}

#[test]
fn leviathan_keeps_the_same_card_and_water_affinity_after_becoming_a_minion() {
    let mut state = realm();
    let sq = 0;
    let leviathan = card("Island Leviathan");
    state.sites[usize::from(sq)] = Some(Site::played(leviathan, 0, sq));
    let activate = Action::TransformSite { sq };
    let pond = state.sites[1].take();
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&activate));
    assert!(apply_action_without_hooks(&mut state, 0, activate).is_err());
    state.sites[1] = pond;
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&activate));
    let mut trace = vec![];
    apply_action_with::<true, _>(&mut state, 0, activate, &NoopRegistry, &mut trace).unwrap();

    let unit = *state.units.last().unwrap();
    assert_eq!(
        (unit.card, unit.physical_card(), unit.sq),
        (leviathan, leviathan, sq)
    );
    assert_eq!(state.unit_attack(&unit), 8);
    assert!(state.treats_as_evil(&unit, 0));
    assert_ne!(unit.entered_turn, state.turn);
    assert!(state.sites[usize::from(sq)].unwrap().is_rubble);
    assert_ne!(state.terrain_masks().water & bit(sq), 0);
    assert_eq!(state.thresholds_of(0).water, 8);
    assert!(
        trace
            .iter()
            .all(|event| event.hook_kind != HookKind::Genesis)
    );
    let index = state.unit_index(unit.id).unwrap();
    state.units[index].damage = 8;
    check_state_based(&mut state);
    assert_eq!(state.players[0].cemetery.as_slice(), [leviathan]);
    assert_eq!(state.thresholds_of(0).water, 7);
}

#[test]
fn simulacrum_copying_an_animated_artifact_enters_as_the_artifact() {
    let mut state = realm();
    let (aegis, simulacrum) = (card("Gilded Aegis"), card("Selfsame Simulacrum"));
    state.sites[1] = Some(Site::played(card("Infusion Factory"), 0, 1));
    let source = state.next_id;
    state.next_id += 1;
    state.artifacts.push(Artifact {
        id: source, card: aegis, owner: 1, controller: 1, sq: 2, region: Region::Surface,
        carried_by: None, tapped: false, facing: 0,
    });
    check_state_based(&mut state);
    assert_eq!(unit(&state, source).card, aegis);

    state.players[0].hand.push(simulacrum);
    // Beside the animated Aegis, and out of the Factory's reach.
    let cast = Action::CastMinion { hand_idx: 0, sq: 3, region: Region::Surface };
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    apply_action_without_hooks(&mut state, 0, Action::ChooseEntity { entity_id: Some(source) }).unwrap();
    let copy = state.artifacts[0];
    assert_eq!((copy.card, copy.owner, copy.sq, copy.carried_by), (aegis, 0, 3, None));

    // The Factory animates the copy. It is still the Simulacrum when it dies.
    state.artifacts[0].sq = 2;
    check_state_based(&mut state);
    let animated = *unit(&state, copy.id);
    assert_eq!((animated.card, animated.physical_card()), (aegis, simulacrum));
    let index = state.unit_index(copy.id).unwrap();
    state.units[index].damage = 100;
    check_state_based(&mut state);
    assert!(state.unit_index(copy.id).is_none() && state.artifacts.is_empty());
    assert_eq!(state.players[0].cemetery.as_slice(), [simulacrum]);
}

#[test]
fn simulacrum_can_copy_the_permanently_transformed_leviathan() {
    let mut state = realm();
    let leviathan = card("Island Leviathan");
    state.sites[0] = Some(Site::played(leviathan, 0, 0));
    apply_action_without_hooks(&mut state, 0, Action::TransformSite { sq: 0 }).unwrap();
    let source = state.units.last().unwrap().id;
    let simulacrum = card("Selfsame Simulacrum");
    state.players[0].hand.push(simulacrum);
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq: 1,
            region: Region::Surface,
        },
    )
    .unwrap();
    apply_action_without_hooks(
        &mut state,
        0,
        Action::ChooseEntity { entity_id: Some(source) },
    )
    .unwrap();

    let copy = state.units.last().unwrap();
    assert_eq!((copy.card, copy.physical_card()), (leviathan, simulacrum));
    assert_eq!(state.unit_attack(copy), 8);
    assert_eq!(state.thresholds_of(0).water, 9);
    assert_eq!(
        state
            .units
            .iter()
            .filter(|unit| unit.card == leviathan)
            .count(),
        2
    );
}

#[test]
fn a_site_transform_preserves_the_turn_it_entered() {
    let mut state = realm();
    let sq = 8;
    let leviathan = card("Island Leviathan");
    state.players[0].hand.push(leviathan);
    apply_action_without_hooks(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq }).unwrap();
    apply_action_without_hooks(&mut state, 0, Action::TransformSite { sq }).unwrap();

    let awakened = state.units.last().unwrap();
    assert_eq!(awakened.entered_turn, state.turn);
    assert_eq!(awakened.card, leviathan);
}

#[test]
fn horns_of_behemoth_leaves_rubble_and_preserves_its_fire_affinity() {
    let mut state = realm();
    let horns = card("Horns of Behemoth");
    state.sites[0] = Some(Site::played(horns, 0, 0));
    for sq in 1..6 {
        state.sites[sq] = Some(Site::played(card("Arid Desert"), 0, sq as u8));
    }
    let activate = Action::TransformSite { sq: 0 };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&activate));
    apply_action_without_hooks(&mut state, 0, activate).unwrap();

    let awakened = state.units.last().unwrap();
    assert_eq!(awakened.physical_card(), horns);
    assert_eq!(state.unit_attack(awakened), 6);
    assert!(state.treats_as_evil(awakened, 0));
    assert_eq!(state.sites[0].unwrap().card, card("Rubble"));
    assert_eq!(state.terrain_masks().water & bit(0), 0);
    assert_eq!(state.thresholds_of(0).fire, 6);
}

#[test]
fn enemy_copy_is_mandatory_evil_and_strikes_first_only_against_the_original() {
    let mut state = realm();
    let twin = card("Evil Twin");
    state.players[0].hand.push(twin);
    let ally = summon_token_at(&mut state, "Apprentice Wizard", 0, 0, Region::Surface).unwrap();
    let original = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    let other = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    apply_action_without_hooks(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 0, region: Region::Surface }).unwrap();
    let pick = |source| Action::ChooseEntity { entity_id: source };
    let offers = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(offers.contains(&pick(Some(original))));
    for illegal in [pick(None), pick(Some(ally))] {
        assert!(!offers.contains(&illegal));
        assert!(apply_action_without_hooks(&mut state, 0, illegal).is_err());
    }
    apply_action_without_hooks(&mut state, 0, pick(Some(original))).unwrap();
    let id = state.units.last().unwrap().id;
    assert_eq!(unit(&state, id).physical_card(), twin);
    assert!(state.treats_as_evil(unit(&state, id), 0));
    assert!(!state.treats_as_evil(unit(&state, original), 0));
    state.turn += 2;
    for target in [original, other] {
        let mut branch = state.clone();
        sorcery_engine::effects::move_unit_to(&mut branch, target, 0, Region::Surface);
        apply_action_without_hooks(&mut branch, 0, Action::AttackUnit { attacker_id: id, target_id: target }).unwrap();
        assert!(branch.unit_index(target).is_none(), "{:?}", expand_actions_with(&branch,1,&NoopRegistry));
        assert_eq!(branch.unit_index(id).is_some(), target == original);
        assert_eq!(branch.players[0].cemetery.contains(&twin), target != original);
    }
}

// Replay a fixed action tape, including a choice whose order must remain stable
// even when the target has moved into the removed unit's slot.
#[test]
fn seeded_replay_survives_swap_removal_and_transformation() {
    use sorcery_engine::ecs::query::{View, validate_world};
    use sorcery_engine::StaticScriptRegistry;

    fn setup(seed: u32) -> (GameState, u16, u16) {
        let deck = || DeckSpec {
            avatar: card("Sorcerer"),
            spellbook: ["Zap!", "Pollimorph", "Drown", "Swap"].map(card).repeat(3),
            atlas: vec![],
            collection: vec![],
        };
        let mut state = create_game_in_format([deck(), deck()], seed, 0, GameFormat::Constructed);
        state.phase = Phase::Main;
        state.turn = 3;
        for sq in 0..9 {
            let site = if sq == 0 { "Spire" } else { "Pond" };
            state.sites[sq] = Some(Site::played(card(site), 0, sq as u8));
        }
        state.players[0].hand = vec![card("Zap!"), card("Pollimorph")];
        let sq = unit(&state, state.players[0].avatar_unit_id).sq;
        let victim = summon_token_at(&mut state, "Foot Soldier", 1, sq, Region::Surface).unwrap();
        summon_token_at(&mut state, "Skeleton", 1, sq, Region::Surface).unwrap();
        let giant = summon_token_at(&mut state, "Mountain Giant", 1, sq, Region::Surface).unwrap();
        (state, victim, giant)
    }

    let registry = StaticScriptRegistry::build();
    for seed in [1, 817244] {
        let (mut first, victim, giant) = setup(seed);
        let (mut second, _, _) = setup(seed);
        let slot = first.unit_index(victim).unwrap();
        let caster_id = first.players[0].avatar_unit_id;
        let anchor = unit(&first, caster_id).sq;
        let cast = |target, target_sq| Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq,
            target_unit: Some(target),
        };
        let choices = [0, 1, 5, 6].map(|offset| Action::ChooseDestination {
            dest: Loc { sq: anchor + offset, region: Region::Surface },
        });
        let tape = [cast(victim, Some(anchor)), cast(giant, None), choices[3]];
        assert_eq!(format!("{first:?}"), format!("{second:?}"));
        for (step, action) in tape.into_iter().enumerate() {
            let offers = |s: &GameState| [0, 1].map(|p| expand_actions_with(s, p, &registry));
            assert!(offers(&first)[0].contains(&action), "{seed}/{step}: {action:?}");
            #[cfg(feature = "serde")]
            {
                use sorcery_engine::ecs::snapshot::{attempt, first_difference};
                let a = attempt(&mut first, step, 0, action, &registry);
                let b = attempt(&mut second, step, 0, action, &registry);
                assert_eq!(a["result"]["variant"], "Advanced", "{seed}/{step}");
                assert_eq!(first_difference(&a, &b), None, "{seed}/{step}");
            }
            #[cfg(not(feature = "serde"))]
            {
                let advance = |state: &mut GameState| {
                    let mut trace = vec![];
                    apply_action_with::<true, _>(state, 0, action, &registry, &mut trace).unwrap();
                    format!("{trace:?}")
                };
                assert_eq!(advance(&mut first), advance(&mut second), "{seed}/{step}");
            }
            validate_world(View::new(&first)).unwrap();
            assert_eq!(format!("{first:?}"), format!("{second:?}"), "{seed}/{step}");
            assert_eq!(offers(&first), offers(&second), "{seed}/{step}");
            assert!(first.unit_index(victim).is_none());
            assert_eq!(first.units[slot].id, giant);
            if step == 1 {
                assert_eq!(offers(&first)[0], choices);
            }
        }
        assert_eq!(unit(&first, giant).card, card("Frog (Blue)"));
        assert_eq!(unit(&first, giant).sq, anchor + 6);
    }
}

#[cfg(feature = "serde")]
#[test]
fn copying_a_copy_tracks_live_support_and_rejects_a_lost_source() {
    use sorcery_engine::ecs::snapshot::capture;
    let mut state = realm();
    let source = summon_token_at(&mut state, "Profane Revenant", 1, 0, Region::Surface).unwrap();
    let ally = summon_token_at(&mut state, "Skeleton", 0, 1, Region::Surface).unwrap();
    let physical = card("Selfsame Simulacrum");
    state.players[0].hand.extend([physical; 2]);
    state.gain_mana(0, 10);
    let cast = Action::CastMinion { hand_idx: 0, sq: 0, region: Region::Surface };
    let choose = |id| Action::ChooseEntity { entity_id: Some(id) };
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    apply_action_without_hooks(&mut state, 0, choose(source)).unwrap();
    let first = state.units.last().unwrap().id;
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    state.remove_unit(state.unit_index(source).unwrap());
    let views = |s: &GameState| [0, 1].map(|p| observe(s, p.try_into().unwrap(), &NoopRegistry));
    let before = (capture(&state), views(&state));
    assert!(apply_action_without_hooks(&mut state, 0, choose(source)).is_err());
    assert_eq!(before, (capture(&state), views(&state)));
    apply_action_without_hooks(&mut state, 0, choose(first)).unwrap();
    let second = state.units.last().unwrap().id;
    assert_ne!(first, second);
    for id in [first, second] {
        let copy = unit(&state, id);
        assert_eq!((copy.card, copy.physical_card()), (card("Profane Revenant"), physical));
        assert_eq!(state.unit_power(copy), 3);
    }
    state.remove_unit(state.unit_index(ally).unwrap());
    // The two copies share a square. Neither is adjacent to the other.
    for id in [first, second] {
        assert_eq!(state.unit_power(unit(&state, id)), 0);
        let index = state.unit_index(id).unwrap();
        state.units[index].damage = 10;
    }
    check_state_based(&mut state);
    assert_eq!(state.players[0].cemetery.as_slice(), [physical; 2]);
    assert!(state.players[1].cemetery.is_empty());
}
