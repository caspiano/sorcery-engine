use sorcery_engine::session::Player;
use sorcery_engine::engine::PreventionKind;
use sorcery_engine::engine::DamageOrigin;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{
    observation::observe_for_policy,
    query::{View, validate_world},
};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, AttackTarget, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::movement::MovePath;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        23,
        0,
        GameFormat::Constructed,
    );
    state.turn = 3;
    state.phase = Phase::Main;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(
            card(if sq < 12 { "Pond" } else { "Valley" }),
            0,
            sq as u8,
        ));
    }
    state.gain_mana(0, 20);
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn minion(state: &mut GameState, name: &str, seat: u8, sq: u8) -> u16 {
    summon_token_at(state, name, seat, sq, Region::Surface).unwrap()
}

fn cast(state: &mut GameState, name: &str, target: u16) -> Vec<TraceHit> {
    let hand_idx = state.players[0].hand.len() as u8;
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card(name));
    act(
        state,
        0,
        Action::CastMagic {
            hand_idx,
            caster_id,
            target_sq: None,
            target_unit: Some(target),
        },
    )
}

#[track_caller]
fn act(state: &mut GameState, seat: u8, action: Action) -> Vec<TraceHit> {
    let registry = StaticScriptRegistry::build();
    assert!(
        expand_actions_with(state, seat, &registry).contains(&action),
        "{action:?}"
    );
    let mut trace = vec![];
    apply_action_with::<true, _>(state, seat, action, &registry, &mut trace).unwrap();
    assert!(validate_world(View::new(state)).is_ok());
    trace
}

fn drag(eel_id: u16, unit_id: Option<u16>) -> Action {
    Action::ChooseDrag { source_id: eel_id, unit_id }
}

#[test]
fn drown_resumes_nested_eels_and_a_deathrite_before_transferring_the_spell() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let first = minion(&mut state, "Unland Eel", 1, 6);
    let second = minion(&mut state, "Unland Eel", 0, 6);
    let pookas = minion(&mut state, "Pookas", 1, 6);
    let distant = minion(&mut state, "Unland Eel", 1, 7);
    let pookas_slot = state.unit_index(pookas).unwrap();
    state.units[pookas_slot].ward = true;
    let avatar = *state.avatar_of(0).unwrap();
    let item = state.alloc_id();
    state.artifacts.push(Artifact {
        id: item,
        card: card("Kythera Mechanism"),
        owner: 0,
        controller: 0,
        sq: avatar.sq,
        region: avatar.region,
        carried_by: Some(avatar.id),
        tapped: false,
        facing: 0,
    });
    state.players[0]
        .hand
        .extend([card("Valley"), card("Bone Spear")]);
    cast(&mut state, "Drown", first);
    assert_eq!(unit(&state, first).region, Region::Underwater);
    assert_eq!(state.action_player(), 1);
    assert!(!state.players[0].cemetery.contains(&card("Drown")));
    assert_eq!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &registry).visible_choices,
        [
            drag(first, None),
            drag(first, Some(second)),
            drag(first, Some(pookas))
        ],
    );
    let before = format!("{state:?}");
    for (seat, rejected) in [
        (0, drag(first, Some(second))),
        (1, drag(first, Some(distant))),
        (1, drag(second, Some(pookas))),
    ] {
        assert!(
            apply_action_with::<true, _>(&mut state, seat, rejected, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    let mut declined = state.clone();
    act(&mut declined, 1, drag(first, None));
    assert!(declined.players[0].cemetery.contains(&card("Drown")));
    assert_eq!(unit(&declined, second).region, Region::Surface);

    act(&mut state, 1, drag(first, Some(second)));
    assert_eq!(unit(&state, second).region, Region::Underwater);
    assert_eq!(state.action_player(), 0);
    assert!(!state.players[0].cemetery.contains(&card("Drown")));
    let move_trace = act(&mut state, 0, drag(second, Some(pookas)));
    assert!(move_trace.iter().any(|hit| matches!(
        hit.hook_kind,
        HookKind::ForcedMove { mover, .. } if mover == pookas
    )));
    assert!(!state.players[0].cemetery.contains(&card("Drown")));
    let outcomes = [0, 1].map(|outcome| Action::ChooseRandomOutcome { outcome });
    assert_eq!(expand_actions_with(&state, 0, &registry), outcomes);
    for action in outcomes {
        let mut branch = state.clone();
        act(&mut branch, 0, action);
        assert!(!branch.has_pending_response());
        assert!(branch.unit_index(pookas).is_none());
        assert_eq!(branch.players[0].hand.len(), 1);
        assert_eq!(
            branch.players[0]
                .cemetery
                .iter()
                .filter(|&&c| c == card("Drown"))
                .count(),
            1,
        );
    }
}

#[test]
fn an_eel_submerged_with_its_carrier_can_drag_from_the_old_location() {
    let mut state = realm();
    let carrier = minion(&mut state, "Beast of Burden", 0, 6);
    let eel = minion(&mut state, "Unland Eel", 0, 6);
    let frog = minion(&mut state, "Frog", 1, 6);
    let frog_slot = state.unit_index(frog).unwrap();
    state.units[frog_slot].ward = true;
    let slot = state.unit_index(eel).unwrap();
    state.players[0].hand.push(card("All-terrain Vestments"));
    act(
        &mut state,
        0,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: carrier,
        },
    );
    act(
        &mut state,
        0,
        Action::PickUpCargo {
            unit_id: carrier,
            artifacts: 0,
            units: 1 << slot,
        },
    );
    cast(&mut state, "Drown", carrier);
    assert_eq!(
        (unit(&state, eel).region, unit(&state, eel).carried_by),
        (Region::Underwater, Some(carrier))
    );
    act(&mut state, 0, drag(eel, Some(frog)));
    assert_eq!(unit(&state, frog).region, Region::Underwater);
    assert!(unit(&state, frog).ward);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Drown")]);
    assert!(!state.has_pending_response());
}

#[test]
fn bury_changes_location_without_entering_or_leaving_the_site() {
    let mut state = realm();
    state.sites[13] = Some(Site::played(card("Bottomless Pit"), 0, 13));
    let troll = minion(&mut state, "Cave Trolls", 0, 13);
    let trace = cast(&mut state, "Bury", troll);
    assert_eq!(
        (unit(&state, troll).sq, unit(&state, troll).region),
        (13, Region::Underground)
    );
    assert!(!trace.iter().any(|hit| hit.card == card("Bottomless Pit")));
    assert!(trace.iter().any(
        |hit| matches!(hit.hook_kind, HookKind::ForcedMove { mover, .. } if mover == troll)
    ));
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Bury")]);
}

#[test]
fn drown_waits_for_prevention_of_adtonitums_stop_damage() {
    use sorcery_engine::engine::DamagePrevention;
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let adtonitum = minion(&mut state, "Adtonitum", 1, 6);
    let recipient =
        summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 6, Region::Underwater).unwrap();
    let index = state.unit_index(recipient).unwrap();
    state.units[index].power_mod = 5;
    state.units[index].ward = true;
    for (name, bearer) in [
        ("All-terrain Vestments", adtonitum),
        ("Plate of the Whale", recipient),
    ] {
        let bearer = *unit(&state, bearer);
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card(name),
            owner: 1,
            controller: 1,
            sq: bearer.sq,
            region: bearer.region,
            carried_by: Some(bearer.id),
            tapped: false,
            facing: 0,
        });
    }
    cast(&mut state, "Drown", adtonitum);
    act(
        &mut state,
        1,
        Action::ChooseDamage { origin: DamageOrigin::Unit(adtonitum), deal: true },
    );
    let offers = [DamagePrevention::Spend(PreventionKind::Bearer), DamagePrevention::Ward].map(|effect| {
        Action::ChooseDamagePrevention {
            unit_id: recipient,
            effect,
        }
    });
    assert_eq!(expand_actions_with(&state, 1, &registry), offers);
    assert!(state.players[0].cemetery.is_empty());
    for (choice, ward) in offers.into_iter().zip([true, false]) {
        let mut branch = state.clone();
        act(&mut branch, 1, choice);
        assert_eq!(unit(&branch, recipient).ward, ward);
        assert_eq!(unit(&branch, recipient).damage, 0);
        assert_eq!(branch.players[0].cemetery.as_slice(), &[card("Drown")]);
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn adtonitum_stops_underwater_and_keeps_drown_pending_through_the_random_choice() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let adtonitum = minion(&mut state, "Adtonitum", 1, 6);
    let surface = minion(&mut state, "Coral-Reef Kelpie", 0, 6);
    let recipients = [0, 1].map(|seat| {
        summon_token_at(&mut state, "Coral-Reef Kelpie", seat, 6, Region::Underwater).unwrap()
    });
    let sturdy = state.unit_index(recipients[1]).unwrap();
    state.units[sturdy].temp_power = 2;
    assert_eq!(state.unit_defence(unit(&state, recipients[1])), 5);
    for name in ["All-terrain Vestments", "Kythera Mechanism"] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card(name),
            owner: 1,
            controller: 1,
            sq: 6,
            region: Region::Surface,
            carried_by: Some(adtonitum),
            tapped: false,
            facing: 0,
        });
    }

    cast(&mut state, "Drown", adtonitum);
    assert_eq!(unit(&state, adtonitum).region, Region::Underwater);
    assert_eq!(state.action_player(), 1);
    assert!(state.players[0].cemetery.is_empty());
    let choices = [false, true].map(|deal_damage| Action::ChooseDamage { origin: DamageOrigin::Unit(adtonitum), deal: deal_damage });
    assert!(expand_actions_with(&state, 0, &registry).is_empty());
    assert_eq!(expand_actions_with(&state, 1, &registry), choices);

    for origin in [DamageOrigin::Projectile, DamageOrigin::Unit(adtonitum + 1)] {
        assert!(state.apply(Player::P1, Action::ChooseDamage { origin, deal: true }).is_err());
        assert_eq!(expand_actions_with(&state, 1, &registry), choices);
    }
    let mut declined = state.clone();
    act(&mut declined, 1, choices[0]);
    assert_eq!(declined.players[0].cemetery.as_slice(), &[card("Drown")]);
    assert!(
        recipients
            .iter()
            .all(|&id| declined.unit_index(id).is_some())
    );

    act(&mut state, 1, choices[1]);
    assert!(state.players[0].cemetery.is_empty());
    let outcomes = recipients.map(|outcome| Action::ChooseRandomOutcome { outcome });
    assert_eq!(expand_actions_with(&state, 1, &registry), outcomes);
    for (index, outcome) in outcomes.into_iter().enumerate() {
        let mut branch = state.clone();
        act(&mut branch, 1, outcome);
        if index == 0 {
            assert!(branch.unit_index(recipients[index]).is_none());
        } else {
            assert_eq!(unit(&branch, recipients[index]).damage, 3);
        }
        assert_eq!(unit(&branch, recipients[1 - index]).damage, 0);
        assert!(branch.unit_index(adtonitum).is_some());
        assert!(branch.unit_index(surface).is_some());
        assert_eq!(
            branch.players[0]
                .cemetery
                .iter()
                .filter(|&&c| c == card("Drown"))
                .count(),
            1
        );
        assert!(!branch.has_pending_response());
    }
}

fn ready(state: &mut GameState, unit: u16) {
    let slot = state.unit_index(unit).unwrap();
    state.units[slot].entered_turn = 0;
}

#[test]
fn ordinary_eel_submerge_holds_the_remaining_path_through_a_nested_drag() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let eel = minion(&mut state, "Unland Eel", 0, 6);
    let other_eel = minion(&mut state, "Unland Eel", 1, 6);
    let frog = minion(&mut state, "Frog", 1, 6);
    let elsewhere = minion(&mut state, "Frog", 1, 7);
    ready(&mut state, eel);
    state.players[0].hand.push(card("Wings of Invention"));
    act(
        &mut state,
        0,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: eel,
        },
    );
    let submerge = Loc {
        sq: 6,
        region: Region::Underwater,
    };
    let dest = Loc {
        sq: 7,
        region: Region::Underwater,
    };
    let path = MovePath::from_steps(&[submerge, dest]).unwrap();
    let trace = act(
        &mut state,
        0,
        Action::MoveByPath {
            unit_id: eel,
            path,
            attack: None,
        },
    );
    assert_eq!(
        (unit(&state, eel).sq, unit(&state, eel).region),
        (6, Region::Underwater)
    );
    assert!(trace.iter().any(|hit| matches!(hit.hook_kind, HookKind::MovementStep { mover, to } if mover == eel && to == submerge)));
    assert!(!trace.iter().any(|hit| matches!(hit.hook_kind, HookKind::MovementStep { mover, to } if mover == eel && to == dest)));
    let choices = expand_actions_with(&state, 0, &registry);
    assert!(choices.contains(&drag(eel, Some(other_eel))));
    assert!(!choices.contains(&drag(eel, Some(elsewhere))));
    assert!(state.pending_attack().is_none());
    act(&mut state, 0, drag(eel, Some(other_eel)));
    assert_eq!(state.action_player(), 1);
    assert_eq!(unit(&state, eel).sq, 6);
    assert_eq!(unit(&state, other_eel).region, Region::Underwater);
    let trace = act(&mut state, 1, drag(other_eel, Some(frog)));
    assert_eq!(unit(&state, frog).region, Region::Underwater);
    assert_eq!(unit(&state, elsewhere).region, Region::Surface);
    assert_eq!(
        (unit(&state, eel).sq, unit(&state, eel).region),
        (7, Region::Underwater)
    );
    assert_eq!(trace.iter().filter(|hit| matches!(hit.hook_kind, HookKind::MovementStep { mover, to } if mover == eel && to == dest)).count(), 1);
}

#[test]
fn adtonitum_only_stops_at_the_final_step_and_waits_before_a_declared_attack() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let adtonitum = minion(&mut state, "Adtonitum", 0, 6);
    let midway = minion(&mut state, "Frog", 1, 7);
    let victim = minion(&mut state, "Bosk Troll", 1, 8);
    let other = minion(&mut state, "Foot Soldier", 1, 8);
    ready(&mut state, adtonitum);
    state.players[0].hand.push(card("Kythera Mechanism"));
    act(
        &mut state,
        0,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: adtonitum,
        },
    );
    let steps = [7, 8].map(|sq| Loc {
        sq,
        region: Region::Surface,
    });
    let path = MovePath::from_steps(&steps).unwrap();
    let mut trace = vec![];
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::MoveByPath {
            unit_id: adtonitum,
            path,
            attack: Some(AttackTarget::Unit(victim)),
        },
        &registry,
        &mut trace,
    )
    .unwrap();
    assert_eq!(unit(&state, adtonitum).sq, 8);
    assert!(state.pending_attack().is_none());
    assert!(
        !trace
            .iter()
            .any(|hit| hit.hook_kind == HookKind::MoveAttackResolved)
    );
    let choices = [false, true].map(|deal_damage| Action::ChooseDamage { origin: DamageOrigin::Unit(adtonitum), deal: deal_damage });
    assert_eq!(expand_actions_with(&state, 0, &registry), choices);
    let mut declined = state.clone();
    let after = act(&mut declined, 0, choices[0]);
    assert!(
        after
            .iter()
            .any(|hit| hit.hook_kind == HookKind::MoveAttackResolved)
    );

    act(&mut state, 0, choices[1]);
    assert!(state.pending_attack().is_none());
    let outcomes = [victim, other].map(|outcome| Action::ChooseRandomOutcome { outcome });
    assert_eq!(expand_actions_with(&state, 0, &registry), outcomes);
    for (index, outcome) in outcomes.into_iter().enumerate() {
        let mut branch = state.clone();
        let trace = act(&mut branch, 0, outcome);
        assert!(branch.unit_index(midway).is_some());
        assert!(branch.unit_index([victim, other][index]).is_none());
        assert_eq!(
            trace
                .iter()
                .any(|hit| hit.hook_kind == HookKind::MoveAttackResolved),
            index == 1
        );
    }
}

#[test]
fn ordinary_surfacing_does_not_trigger_bottomless_pit_at_the_same_site() {
    let mut state = realm();
    state.sites[13] = Some(Site::played(card("Bottomless Pit"), 0, 13));
    let troll = summon_token_at(&mut state, "Cave Trolls", 0, 13, Region::Underground).unwrap();
    ready(&mut state, troll);
    let trace = act(
        &mut state,
        0,
        Action::MoveUnit {
            unit_id: troll,
            dest: Loc {
                sq: 13,
                region: Region::Surface,
            },
        },
    );
    assert_eq!(unit(&state, troll).region, Region::Surface);
    assert!(!trace.iter().any(|hit| hit.card == card("Bottomless Pit")));
}

#[test]
fn nearby_protection_distinguishes_enemy_movement_from_any_submerge() {
    for seat in [0, 1] {
        for (source, protects) in [("Old Salt Anchorman", seat == 1), ("Driftwood Marrows", true)] {
            for (owner, sq, near_ally) in [(seat, 7, true), (1 - seat, 7, false), (seat, 9, false)] {
                let mut state = realm();
                let victim = minion(&mut state, "Coral-Reef Kelpie", seat, 6);
                // Exercise the automaton as a unit, as in the artifact suite.
                let guard = minion(&mut state, "Foot Soldier", owner, sq);
                let index = state.unit_index(guard).unwrap();
                state.units[index].card = card(source);
                state.players[0].hand.push(card("Stormy Seas"));
                let action = Action::CastMagic {
                    hand_idx: 0, caster_id: state.players[0].avatar_unit_id,
                    target_sq: Some(6), target_unit: None,
                };
                act(&mut state, 0, action);
                let expected = if protects && near_ally { Region::Surface } else { Region::Underwater };
                assert_eq!(unit(&state, victim).region, expected, "{source} {seat} {owner} {sq}");
            }
        }
    }
}

#[cfg(feature = "serde")]
#[test]
fn nested_drag_replays_each_suspended_choice_and_its_settlement() {
    use sorcery_engine::ecs::snapshot::{attempt_for_parity, first_difference};

    let registry = StaticScriptRegistry::build();
    for accept in [false, true] {
        let play = || {
            let mut state = realm();
            let first = minion(&mut state, "Unland Eel", 1, 6);
            let second = minion(&mut state, "Unland Eel", 0, 6);
            let third = minion(&mut state, "Unland Eel", 1, 6);
            state.players[0].hand.push(card("Drown"));
            let drown = Action::CastMagic {
                hand_idx: 0,
                caster_id: state.players[0].avatar_unit_id,
                target_sq: None,
                target_unit: Some(first),
            };
            let actions = [
                (0, drown),
                (1, drag(first, Some(second))),
                (0, drag(second, accept.then_some(third))),
            ];
            let attempts = actions.into_iter().enumerate().map(|(step, (seat, action))| {
                let snapshot = attempt_for_parity(&mut state, step, seat, action, &registry);
                assert_eq!(snapshot["result"]["variant"], "Advanced");
                snapshot
            }).collect::<Vec<_>>();
            assert_eq!(attempts[0]["action_player"], 1);
            assert_eq!(attempts[1]["action_player"], 0);
            assert_eq!(unit(&state, third).region == Region::Underwater, accept);
            assert!(!state.has_pending_response());
            assert_eq!(state.players[0].cemetery.iter().filter(|&&c| c == card("Drown")).count(), 1);
            attempts
        };
        let recorded = play();
        for (step, (a, b)) in recorded.iter().zip(play()).enumerate() {
            assert_eq!(first_difference(a, &b), None, "drag replay at step {step}");
        }
    }
}

/// Includes scenario construction, validation and settlement. This is a
/// workload probe, not a measurement of a single depth transition.
#[cfg(feature = "copy-profile")]
#[test]
#[ignore = "run in isolation with --nocapture"]
fn profile_nested_depth() {
    use sorcery_engine::state::{take_copy_detail, take_copy_profile};
    use std::time::Instant;
    let workloads: [(&str, fn()); 3] = [
        ("nested", drown_resumes_nested_eels_and_a_deathrite_before_transferring_the_spell),
        ("cargo", an_eel_submerged_with_its_carrier_can_drag_from_the_old_location),
        ("path", ordinary_eel_submerge_holds_the_remaining_path_through_a_nested_drag),
    ];
    for (name, run) in workloads {
        run();
        take_copy_detail();
        take_copy_profile();
        let mut samples = [0; 101];
        for ns in &mut samples {
            let start = Instant::now();
            run();
            *ns = start.elapsed().as_nanos();
        }
        samples.sort_unstable();
        let detail = take_copy_detail();
        assert!(!detail.depth_suspensions.is_empty());
        assert_eq!(detail.catalog_ns, detail.modifiers_ns + detail.choices_ns +
            detail.abilities_ns + detail.usage_ns + detail.pending_ns);
        eprintln!("{name} p50_ns={} p95_ns={} copies={:?} {detail:?}",
            samples[50], samples[95], take_copy_profile());
    }
}

#[cfg(feature = "copy-profile")]
#[test]
fn copied_depth_prompt_preserves_ordered_offers() {
    use sorcery_engine::state::{take_copy_detail, take_copy_profile};
    let mut source = realm();
    let first = minion(&mut source, "Unland Eel", 1, 6);
    minion(&mut source, "Unland Eel", 0, 6);
    cast(&mut source, "Drown", first);
    let registry = StaticScriptRegistry::build();
    let offers = expand_actions_with(&source, 1, &registry);
    assert!(offers.contains(&drag(first, None)));
    let mut scratch = realm();
    take_copy_detail();
    take_copy_profile();
    for _ in 0..1024 {
        scratch.clone_from(std::hint::black_box(&source));
    }
    let detail = take_copy_detail();
    let totals = take_copy_profile();
    assert_eq!(totals[0], 1024);
    assert_eq!(totals[1], detail.resolution_ns + detail.turn_ns + detail.catalog_ns);
    assert_eq!(detail.catalog_ns, detail.modifiers_ns + detail.choices_ns +
        detail.abilities_ns + detail.usage_ns + detail.pending_ns);
    assert_eq!(format!("{source:?}"), format!("{scratch:?}"));
    assert_eq!(offers, expand_actions_with(&scratch, 1, &registry));
    eprintln!("suspended copies={totals:?} {detail:?}");
}
