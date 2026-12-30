use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::engine::AttackTarget;

fn move_to(id: u16, sq: u8) -> Action {
    Action::MoveUnit {
        unit_id: id,
        dest: surface(sq),
    }
}

fn finish_move(id: u16, target: Option<AttackTarget>) -> Action {
    Action::ChooseMoveAttack {
        attacker_id: id,
        target,
    }
}

fn intercept(id: u16) -> Action {
    Action::Intercept { unit_id: Some(id) }
}

fn defend(state: &GameState, id: u16) -> Action {
    Action::Defend {
        units: 1 << state.unit_index(id).unwrap(),
    }
}

// Defend depends on the location of the attack and the defender's own movement.
// An untapped defender may join in place even when it is Immobile.
#[test]
fn defense_range_matches_each_movement_mode_from_every_square() {
    for player in 0..=1 {
        for name in [
            "Bosk Troll",
            "Rimland Nomads",
            "Grain Sparrow",
            "Pudge Butcher",
        ] {
            for sq in 0..20 {
                let (dx, dy) = ((sq % 5u8).abs_diff(2), (sq / 5u8).abs_diff(1));
                let in_range = match name {
                    "Grain Sparrow" => dx.max(dy) <= 1,
                    "Rimland Nomads" => dx + dy <= 2,
                    "Pudge Butcher" => dx + dy == 0,
                    _ => dx + dy <= 1,
                };
                for tapped in [false, true] {
                    let mut state = realm(player);
                    let other = 1 - player;
                    let attacker_id = minion(&mut state, "Bosk Troll", player, 7);
                    let guard = minion(&mut state, name, other, sq);
                    get_mut(&mut state, guard).tapped = tapped;
                    state.sites[7] = Some(Site::played(card("Valley"), other, 7));
                    let action = defend(&state, guard);
                    act(
                        &mut state,
                        player,
                        Action::AttackSite { attacker_id, sq: 7 },
                    );
                    assert_eq!(
                        choices(&state, other).contains(&action),
                        !tapped && in_range,
                        "{name} at {sq}, tapped {tapped}, active {player}"
                    );
                    if !tapped && in_range {
                        act(&mut state, other, action);
                        if let Some(route) = choices(&state, other).into_iter().find(|choice| {
                            matches!(choice, Action::MoveByPath { unit_id, .. } if *unit_id == guard)
                        }) {
                            act(&mut state, other, route);
                        }
                        assert_eq!(state.avatar_of(other).unwrap().life, 20);
                        if state.unit_index(guard).is_some() {
                            assert_eq!(get(&state, guard).sq, 7);
                            assert!(get(&state, guard).tapped);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_stealthed_defender_becomes_a_legal_target_and_chooses_whether_the_ally_stays() {
    for player in 0..=1 {
        let other = 1 - player;
        let mut state = realm(player);
        let attacker_id = minion(&mut state, "Bosk Troll", player, 7);
        let target_id = minion(&mut state, "Foot Soldier", other, 7);
        let guard = minion(&mut state, "Amazon Warriors", other, 7);
        get_mut(&mut state, guard).stealth = true;
        let direct = Action::AttackUnit {
            attacker_id,
            target_id: guard,
        };
        assert!(!choices(&state, player).contains(&direct));
        act(
            &mut state,
            player,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        let join = defend(&state, guard);
        act(&mut state, other, join);
        for stay in [false, true] {
            let mut branch = state.clone();
            act(&mut branch, other, Action::StayInFight { stay });
            if stay {
                act(
                    &mut branch,
                    player,
                    Action::AllocateDamage {
                        target_id,
                        amount: 1,
                    },
                );
            }
            assert_eq!(branch.unit_index(target_id).is_none(), stay);
            assert_eq!(get(&branch, guard).damage, if stay { 2 } else { 3 });
            assert!(branch.unit_index(attacker_id).is_none());
        }
    }
}

// Intercept. The moving player's decision to decline an attack opens the window.
// A legal interceptor must already be at the final location.
#[test]
fn interception_requires_a_ready_unit_at_the_final_location_that_can_reach_the_mover() {
    for mover_name in ["Bosk Troll", "Cloud Spirit"] {
        for name in ["Bosk Troll", "Grain Sparrow", "Belmotte Longbowmen"] {
            for sq in 0..20 {
                for (tapped, stealth) in [(false, false), (true, false), (false, true)] {
                    let mut state = realm(0);
                    let mover = minion(&mut state, mover_name, 0, 6);
                    let guard = minion(&mut state, name, 1, sq);
                    get_mut(&mut state, guard).tapped = tapped;
                    get_mut(&mut state, mover).stealth = stealth;
                    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
                    act(&mut state, 0, move_to(mover, 7));
                    assert_eq!(state.pending_intercept(), None);
                    act(&mut state, 0, finish_move(mover, None));
                    let eligible = !tapped
                        && !stealth
                        && sq == 7
                        && (mover_name != "Cloud Spirit" || name != "Bosk Troll");
                    assert_eq!(
                        choices(&state, 1).contains(&intercept(guard)),
                        eligible,
                        "{mover_name}, {name} at {sq}, tapped {tapped}, stealth {stealth}"
                    );
                    assert_eq!(state.pending_intercept(), eligible.then_some(mover));
                }
            }
        }
    }
}

// Varmint Warrens protects Beasts from targeting. Defend and Intercept
// do not target the enemy, but both still have to respect its Stealth.
#[test]
fn warrens_block_attacks_on_beasts_but_only_stealth_prevents_a_combat_response() {
    for stealth in [false, true] {
        for crossbow in [false, true] {
            let mut s = realm(0);
            s.sites[7] = Some(Site::played(card("Varmint Warrens"), 1, 7));
            let beast = minion(&mut s, "Brown Bears", 0, 6);
            let guard = minion(&mut s, "Bosk Troll", 1, 7);
            get_mut(&mut s, beast).stealth = stealth;
            if crossbow {
                sorcery_engine::effects::conjure_artifact_for(
                    &mut s,
                    "Truesight Crossbow",
                    1,
                    7,
                    Region::Surface,
                    Some(guard),
                );
            }
            let mut direct = s.clone();
            direct.active_player = 1;
            get_mut(&mut direct, beast).sq = 7;
            let attack = Action::AttackUnit {
                attacker_id: guard,
                target_id: beast,
            };
            assert!(!choices(&direct, 1).contains(&attack));
            direct.sites[7] = Some(Site::played(card("Valley"), 1, 7));
            assert_eq!(choices(&direct, 1).contains(&attack), !stealth || crossbow);
            act(&mut s, 0, move_to(beast, 7));
            for target in [None, Some(AttackTarget::Site)] {
                let mut branch = s.clone();
                let reply = if target.is_some() {
                    defend(&branch, guard)
                } else {
                    intercept(guard)
                };
                act(&mut branch, 0, finish_move(beast, target));
                assert_eq!(
                    choices(&branch, 1).contains(&reply),
                    !stealth || crossbow,
                    "{target:?}"
                );
            }
        }
    }
}

// Codex, Intercept diagrams. D -> C -> A. A and B share a border.
const A: u8 = 12;
const B: u8 = 13;
const C: u8 = 7;
const D: u8 = 2;

#[test]
fn moving_past_or_away_from_a_troll_allows_defense_but_no_intercept() {
    for (name, origin) in [("Rimland Nomads", D), ("Foot Soldier", C)] {
        let mut state = realm(0);
        let mover = minion(&mut state, name, 0, origin);
        let troll = minion(&mut state, "Bosk Troll", 1, C);
        act(&mut state, 0, move_to(mover, A));
        assert_eq!(get(&state, mover).sq, A);
        let mut decline = state.clone();
        act(&mut decline, 0, finish_move(mover, None));
        assert!(!decline.has_pending_response());
        assert!(!get(&decline, troll).tapped);
        let join = defend(&state, troll);
        act(&mut state, 0, finish_move(mover, Some(AttackTarget::Site)));
        act(&mut state, 1, join);
        assert_eq!(get(&state, troll).sq, A);
        assert!(state.unit_index(mover).is_none());
    }
}

#[test]
fn the_troll_can_stop_the_wizard_after_a_move_but_not_a_blink() {
    let mut state = realm(0);
    state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
    state.sites[C as usize] = Some(Site::played(card("Valley"), 1, C));
    let wizard = minion(&mut state, "Apprentice Wizard", 0, D);
    let troll = minion(&mut state, "Bosk Troll", 1, C);
    minion(&mut state, "Queen of Midland", 1, B);
    minion(&mut state, "Queen Guinevere", 1, B);
    let mut step = state.clone();
    act(&mut step, 0, move_to(wizard, C));
    for attack in [None, Some(AttackTarget::Site)] {
        let mut branch = step.clone();
        act(&mut branch, 0, finish_move(wizard, attack));
        let reply = if attack.is_some() {
            defend(&branch, troll)
        } else {
            intercept(troll)
        };
        act(&mut branch, 1, reply);
        assert!(branch.unit_index(wizard).is_none());
        assert!(get(&branch, troll).tapped);
    }
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Blink"));
    act(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    act(
        &mut state,
        0,
        Action::Teleport {
            unit_id: wizard,
            dest: surface(C),
        },
    );
    assert_eq!(get(&state, wizard).sq, C);
    assert!(state.pending_intercept().is_none());
    assert!(!get(&state, troll).tapped);
}

// Codex, Intercept Without Moving. Both parts of Move and Attack are optional.
#[test]
fn no_step_and_no_attack_still_permit_interception() {
    for player in 0..=1 {
        let mut state = realm(player);
        let mover = minion(&mut state, "Autumn Unicorn", player, C);
        let guard = minion(&mut state, "Amazon Warriors", 1 - player, C);
        let stand = choices(&state, player)
            .into_iter()
            .find(|choice| match choice {
                Action::MoveUnit { unit_id, dest } => *unit_id == mover && *dest == surface(C),
                Action::MoveByPath {
                    unit_id,
                    path,
                    attack: None,
                } => *unit_id == mover && path.is_empty(),
                _ => false,
            })
            .expect("offer a zero-step Move and Attack");
        act(&mut state, player, stand);
        if state.pending_intercept().is_none() {
            act(&mut state, player, finish_move(mover, None));
        }
        assert!(get(&state, mover).tapped);
        act(&mut state, 1 - player, intercept(guard));
        assert!(state.unit_index(mover).is_none());
    }
}

// Codex, Intercept and Fight. Multiple interceptors fight as one group. A
// one-power unit gets one strike to divide, even when two units intercept.
#[test]
fn multiple_interceptors_fight_together_before_either_side_takes_damage() {
    for reverse in [false, true] {
        let mut state = realm(0);
        let mover = minion(&mut state, "Foot Soldier", 0, D);
        let mut guards = [0, 1].map(|_| minion(&mut state, "Foot Soldier", 1, C));
        if reverse {
            guards.reverse();
        }
        act(&mut state, 0, move_to(mover, C));
        act(&mut state, 0, finish_move(mover, None));
        act(&mut state, 1, intercept(guards[0]));
        assert!(
            state.unit_index(mover).is_some(),
            "offer all intercepts before the fight"
        );
        assert!(state.unit_index(guards[0]).is_some());
        act(&mut state, 1, intercept(guards[1]));
        let assign = Action::AllocateDamage {
            target_id: guards[0],
            amount: 1,
        };
        act(&mut state, 0, assign);
        assert!(state.unit_index(mover).is_none());
        assert!(state.unit_index(guards[0]).is_none());
        assert!(get(&state, guards[1]).tapped);
    }
}

// Defend / Movement Paths for Defending. A trigger is ignored when deciding
// which paths can be declared. It still resolves on the path actually chosen.
#[test]
fn a_defender_can_declare_either_route_when_only_one_crosses_a_pit() {
    // The Steed has a direct step and an optional three-step detour.
    // The Nomads have two equally short routes, one over the Pit.
    for (name, start, pit, paths) in [
        ("Phantom Steed", 6, 12, [&[11, 12, 7][..], &[7][..]]),
        ("Rimland Nomads", 11, 6, [&[6, 7][..], &[12, 7][..]]),
        ("Rimland Nomads", 11, 12, [&[6, 7][..], &[12, 7][..]]),
    ] {
        let mut state = realm(0);
        state.sites[pit as usize] = Some(Site::played(card("Bottomless Pit"), 0, pit));
        state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
        let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
        let guard = minion(&mut state, name, 1, start);
        act(&mut state, 0, Action::AttackSite { attacker_id, sq: 7 });
        let join = defend(&state, guard);
        act(&mut state, 1, join);
        for steps in paths {
            let route = choices(&state, 1)
                .into_iter()
                .find(|choice| {
                    matches!(choice, Action::MoveByPath { unit_id, path, attack: None }
                    if *unit_id == guard && path.steps().eq(steps.iter().copied().map(surface)))
                })
                .unwrap_or_else(|| {
                    panic!("{name} defender must be able to choose route {steps:?}")
                });
            let mut branch = state.clone();
            act(&mut branch, 1, route);
            let dies = steps.contains(&pit);
            assert_eq!(branch.unit_index(guard).is_none(), dies);
            assert_eq!(
                branch.avatar_of(1).unwrap().life,
                if dies { 19 } else { 20 }
            );
        }
    }
}

// The hosted decision must expose the same routes and enforce the same
// endpoint, movement budget and seat, without mutating a rejected choice.
#[test]
fn a_defense_route_is_a_checked_hosted_choice() {
    use sorcery_engine::session::{MovePath, Session, SubmitError};
    let mut state = realm(0);
    state.sites[6] = Some(Site::played(card("Bottomless Pit"), 0, 6));
    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
    let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
    let guard = minion(&mut state, "Rimland Nomads", 1, 11);
    act(&mut state, 0, Action::AttackSite { attacker_id, sq: 7 });
    let join = defend(&state, guard);
    act(&mut state, 1, join);

    let mut host = Session::from_study_state(state);
    let player = 1.try_into().unwrap();
    let decision = host.decision(player).unwrap();
    let mut path = MovePath::default();
    assert_eq!(
        host.route_extensions(0.try_into().unwrap(), &decision, guard, path),
        Err(SubmitError::WrongViewer)
    );
    for sq in [12, 7] {
        path = host
            .route_extensions(player, &decision, guard, path)
            .unwrap()
            .into_iter()
            .find(|path| path.destination() == Some(surface(sq)))
            .unwrap();
        assert_eq!(decision.route_choice(guard, path).is_some(), sq == 7);
    }
    let over_budget = MovePath::from_steps(&[6, 11, 12, 7].map(surface)).unwrap();
    let rejected = decision.route_choice(guard, over_budget).unwrap();
    assert!(host.submit(player, &decision, rejected).is_err());
    let choice = decision.route_choice(guard, path).unwrap();
    host.submit(player, &decision, choice).unwrap();
    assert_eq!(
        host.route_extensions(player, &decision, guard, path),
        Err(SubmitError::Stale)
    );
}

// Codex, Mandatory Actions, War Horse example. Only after its carrier
// completes the move does the Troll have a way to attack the Green Knight.
#[test]
fn entering_attack_range_while_carried_immediately_binds_the_passenger() {
    for player in 0..=1 {
        let mut state = realm(player);
        let origin = if player == 0 { 6 } else { 11 };
        let middle = origin + 1;
        let dest = origin + 2;
        let knight = minion(&mut state, "The Green Knight", 1 - player, dest);
        let troll = minion(&mut state, "Bosk Troll", player, origin);
        assert!(choices(&state, player).contains(&Action::EndTurn));
        state.players[player as usize].hand.push(card("War Horse"));
        state.sites[origin as usize] = Some(Site::played(card("Arid Desert"), player, origin));
        act(
            &mut state,
            player,
            Action::CastMinion {
                hand_idx: 0,
                sq: origin,
                region: Region::Surface,
            },
        );
        let horse = state
            .units
            .iter()
            .find(|u| u.card == card("War Horse"))
            .unwrap()
            .id;
        let pickup = Action::PickUpCargo {
            unit_id: horse,
            units: 1 << state.unit_index(troll).unwrap(),
            artifacts: 0,
        };
        act(&mut state, player, pickup);
        act(&mut state, player, move_to(horse, middle));
        assert_eq!(get(&state, troll).sq, middle);
        assert_eq!(choices(&state, player), [move_to(troll, dest)]);
        act(&mut state, player, move_to(troll, dest));
        let attack = finish_move(troll, Some(AttackTarget::Unit(knight)));
        assert_eq!(choices(&state, player), [attack]);
        act(&mut state, player, attack);
        assert!(state.unit_index(troll).is_none());
        assert_eq!(get(&state, knight).damage, 3);
    }
}

#[test]
fn killing_a_defender_triggers_the_kill_without_a_successful_site_attack() {
    use sorcery_engine::effects::conjure_artifact_for;
    for first_strike in [false, true] {
        let mut s = realm(0);
        let attacker_id = minion(&mut s, "Bosk Troll", 0, 12);
        let guard = minion(&mut s, "Field Laborers", 1, 12);
        conjure_artifact_for(
            &mut s,
            "Screaming Skull",
            0,
            12,
            Region::Surface,
            Some(attacker_id),
        );
        if first_strike {
            conjure_artifact_for(&mut s, "Lance", 0, 12, Region::Surface, Some(attacker_id));
        }
        act(
            &mut s,
            0,
            Action::AttackSite {
                attacker_id,
                sq: 12,
            },
        );
        let join = defend(&s, guard);
        act(&mut s, 1, join);
        assert!(s.players[1].cemetery.contains(&card("Field Laborers")));
        assert!(
            !get(&s, attacker_id).tapped,
            "Screaming Skull rewards the kill"
        );
        assert_eq!(
            get(&s, attacker_id).damage,
            if first_strike { 0 } else { 2 }
        );
        assert!(!s.sites[12].unwrap().successfully_attacked);
        assert_eq!(s.avatar_of(1).unwrap().life, 20);
    }
}

// Defend uses the unit's own legal steps. Reaching the surface from below
// consumes a step, as does stepping out of the void.
#[test]
fn a_guard_can_unburrow_surface_or_voidwalk_to_defend_in_one_step() {
    for (name, region, start, site) in [
        ("Cave Trolls", Region::Underground, 7, "Valley"),
        ("Tide Naiads", Region::Underwater, 7, "Pond"),
        ("Phase Assassin", Region::Void, 6, "Valley"),
    ] {
        for ready in [true, false] {
            let mut state = realm(0);
            state.sites[7] = Some(Site::played(card(site), 1, 7));
            if region == Region::Void {
                state.sites[6] = None;
            }
            let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
            let guard = summon_token_at(&mut state, name, 1, start, region).unwrap();
            get_mut(&mut state, guard).entered_turn = 1;
            get_mut(&mut state, guard).tapped = !ready;
            let join = defend(&state, guard);
            act(&mut state, 0, Action::AttackSite { attacker_id, sq: 7 });
            assert_eq!(choices(&state, 1).contains(&join), ready, "{name}");
            if ready {
                act(&mut state, 1, join);
                let unit = get(&state, guard);
                assert_eq!((unit.sq, unit.region, unit.damage), (7, Region::Surface, 1));
                assert!(unit.tapped && state.unit_index(attacker_id).is_none());
            }
            assert_eq!(
                state.avatar_of(1).unwrap().life,
                if ready { 20 } else { 19 }
            );
        }
    }
}

// Codex Attack 3.a–b and Defend. Choosing one responder immediately changes
// the board. The first to arrive consumes Dark Alley, irrespective of slot order.
#[test]
fn the_defending_player_orders_individual_arrivals_before_choosing_the_next_guard() {
    for reverse in [false, true] {
        let mut state = realm(0);
        let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
        let a = minion(&mut state, "Bosk Troll", 1, 6);
        let b = minion(&mut state, "Amazon Warriors", 1, 8);
        state.sites[7] = Some(Site::played(card("Dark Alley"), 1, 7));
        if reverse {
            state.units.as_mut_slice().reverse();
        }
        act(&mut state, 0, Action::AttackSite { attacker_id, sq: 7 });
        let both = Action::Defend {
            units: (1 << state.unit_index(a).unwrap()) | (1 << state.unit_index(b).unwrap()),
        };
        for (first, second, start) in [(a, b, 8), (b, a, 6)] {
            let mut branch = state.clone();
            let pick = Action::ChooseDefender { unit_id: first };
            act(&mut branch, 1, pick);
            assert_eq!(
                get(&branch, first).sq,
                7,
                "first guard must arrive immediately"
            );
            assert!(get(&branch, first).tapped && get(&branch, first).stealth);
            assert!(!get(&branch, second).tapped);
            assert_eq!(get(&branch, second).sq, start);
            let stop = defend(&branch, first);
            let mut single = branch.clone();
            act(&mut single, 1, stop);
            assert_eq!(get(&single, second).sq, start);
            assert_eq!(get(&single, first).damage, 1);
            let missing_first = defend(&branch, second);
            for invalid in [pick, missing_first] {
                let before = format!("{branch:?}");
                assert!(
                    apply_action_with::<false, _>(&mut branch, 1, invalid, &*CARDS, &mut vec![])
                        .is_err()
                );
                assert_eq!(format!("{branch:?}"), before);
            }
            act(&mut branch, 1, both);
            assert!(get(&branch, second).tapped && !get(&branch, second).stealth);
            assert_eq!(get(&branch, second).sq, 7);
            act(
                &mut branch,
                0,
                Action::AllocateDamage {
                    target_id: second,
                    amount: 1,
                },
            );
            assert_eq!(get(&branch, second).damage, 1);
            assert_eq!(get(&branch, first).damage, 0);
        }
        assert!(!choices(&state, 1).contains(&both));
        assert!(apply_action_with::<false, _>(&mut state, 1, both, &*CARDS, &mut vec![]).is_err());
    }
}

// Lord of Fear FAQ. Check the number of participants at the close of the
// window. A solitary defender still taps and arrives before being removed.
#[test]
fn defending_alone_is_checked_after_arrival_and_after_the_target_can_withdraw() {
    for stay in [None, Some(false), Some(true)] {
        let mut state = realm(0);
        state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
        minion(&mut state, "Lord of Fear", 0, 16);
        let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
        let guard = minion(&mut state, "Bosk Troll", 1, 6);
        let target = stay.map(|_| minion(&mut state, "Amazon Warriors", 1, 7));
        let attack = match target {
            Some(target_id) => Action::AttackUnit {
                attacker_id,
                target_id,
            },
            None => Action::AttackSite { attacker_id, sq: 7 },
        };
        act(&mut state, 0, attack);
        let join = defend(&state, guard);
        act(&mut state, 1, join);
        assert!(get(&state, guard).tapped);
        assert_eq!(get(&state, guard).sq, 7);
        if let Some(stay) = stay {
            act(&mut state, 1, Action::StayInFight { stay });
            if stay {
                act(
                    &mut state,
                    0,
                    Action::AllocateDamage {
                        target_id: guard,
                        amount: 1,
                    },
                );
            }
            assert_eq!(get(&state, guard).damage, i16::from(stay));
            assert_eq!(get(&state, target.unwrap()).damage, i16::from(!stay));
            assert!(state.unit_index(attacker_id).is_none());
        } else {
            assert_eq!(state.avatar_of(1).unwrap().life, 19);
            assert_eq!(get(&state, guard).damage, 0);
            assert_eq!(get(&state, attacker_id).damage, 0);
        }
    }
}

// The original target may withdraw as soon as the first guard arrives.
// Stopping then must not repeat that choice or let the next guard join.
#[test]
fn the_original_target_can_withdraw_before_a_second_guard_is_chosen() {
    for stay in [false, true] {
        let mut state = realm(0);
        let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
        let target_id = minion(&mut state, "Ten-tonne Slug", 1, 7);
        let first = minion(&mut state, "Bosk Troll", 1, 6);
        let other = minion(&mut state, "Amazon Warriors", 1, 8);
        act(
            &mut state,
            0,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        act(&mut state, 1, Action::ChooseDefender { unit_id: first });
        assert_eq!(get(&state, first).sq, 7);
        act(&mut state, 1, Action::StayInFight { stay });
        let stop = defend(&state, first);
        act(&mut state, 1, stop);
        if stay {
            act(
                &mut state,
                0,
                Action::AllocateDamage {
                    target_id,
                    amount: 1,
                },
            );
        }
        assert!(!state.has_pending_response());
        assert_eq!(get(&state, other).sq, 8);
        assert_eq!(get(&state, target_id).damage, i16::from(stay));
        assert_eq!(get(&state, first).damage, i16::from(!stay));
    }
}

#[test]
fn an_interrupted_second_defender_does_not_satisfy_lord_of_fear() {
    let mut state = realm(0);
    let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
    minion(&mut state, "Lord of Fear", 0, 16);
    let first = minion(&mut state, "Bosk Troll", 1, 7);
    let other = minion(&mut state, "Amazon Warriors", 1, 8);
    state.sites[7] = Some(Site::played(card("Bottomless Pit"), 1, 7));
    act(&mut state, 0, Action::AttackSite { attacker_id, sq: 7 });
    act(&mut state, 1, Action::ChooseDefender { unit_id: first });
    let units = (1 << state.unit_index(first).unwrap()) | (1 << state.unit_index(other).unwrap());
    act(&mut state, 1, Action::Defend { units });
    assert!(state.unit_index(other).is_none());
    assert!(get(&state, first).tapped);
    assert_eq!(get(&state, first).damage, 0);
    assert_eq!(state.avatar_of(1).unwrap().life, 19);
}

// A forced site play and a forced attack can be chosen in either order.
// Their restrictions apply both to published choices and direct commands.
#[test]
fn simultaneous_mandatory_actions_are_the_only_legal_replies_at_every_stage() {
    use sorcery_engine::session::MovePath;
    for player in 0..=1 {
        let mut start = realm(player);
        let here = if player == 0 { 0 } else { 19 };
        let avatar = start.players[player as usize].avatar_unit_id;
        start.sites[here] = None;
        // The Avatar remains on the surface when the site beneath them disappears.
        assert_eq!(get(&start, avatar).region, Region::Surface);
        let knight = minion(&mut start, "The Green Knight", 1 - player, 7);
        let spare = minion(&mut start, "Bosk Troll", 1 - player, 7);
        get_mut(&mut start, spare).tapped = true;
        let soldier = minion(&mut start, "Foot Soldier", player, 6);
        start.players[player as usize].hand.push(card("Valley"));
        let play = Action::AvatarPlaySite {
            hand_idx: 0,
            sq: here as u8,
        };
        let move_guard = move_to(soldier, 7);
        let attack = finish_move(soldier, Some(AttackTarget::Unit(knight)));
        let legal = choices(&start, player);
        assert_eq!(legal.len(), 2, "{legal:?}");
        assert!(legal.contains(&play) && legal.contains(&move_guard));
        let reject = |s: &GameState, invalid| {
            let mut branch = s.clone();
            let before = format!("{branch:?}");
            assert!(
                apply_action_with::<false, _>(&mut branch, player, invalid, &*CARDS, &mut vec![])
                    .is_err(),
                "bypassed obligation with {invalid:?}"
            );
            assert_eq!(format!("{branch:?}"), before);
        };
        for invalid in [
            Action::EndTurn,
            move_to(soldier, 11),
            Action::MoveByPath {
                unit_id: soldier,
                path: MovePath::default(),
                attack: None,
            },
        ] {
            reject(&start, invalid);
        }
        for site_first in [false, true] {
            let mut state = start.clone();
            if site_first {
                act(&mut state, player, play);
                assert_eq!(choices(&state, player), [move_guard]);
            }
            act(&mut state, player, move_guard);
            assert_eq!(choices(&state, player), [attack]);
            for invalid in [
                finish_move(soldier, None),
                finish_move(soldier, Some(AttackTarget::Unit(spare))),
            ] {
                reject(&state, invalid);
            }
            act(&mut state, player, attack);
            assert!(state.unit_index(soldier).is_none());
            if !site_first {
                assert_eq!(choices(&state, player), [play]);
                act(&mut state, player, play);
            }
            assert!(choices(&state, player).contains(&Action::EndTurn));
            assert_eq!(get(&state, avatar).region, Region::Surface);
        }
    }
}

#[test]
fn an_obliged_mover_cannot_decline_or_choose_an_incidental_target_directly() {
    let mut state = realm(0);
    let knight = minion(&mut state, "The Green Knight", 1, 7);
    let spare = minion(&mut state, "Bosk Troll", 1, 7);
    let attacker = minion(&mut state, "Foot Soldier", 0, 6);
    act(&mut state, 0, move_to(attacker, 7));
    assert_eq!(
        choices(&state, 0),
        [finish_move(attacker, Some(AttackTarget::Unit(knight)))]
    );
    for invalid in [
        finish_move(attacker, None),
        finish_move(attacker, Some(AttackTarget::Unit(spare))),
    ] {
        let mut branch = state.clone();
        assert!(
            apply_action_with::<false, _>(&mut branch, 0, invalid, &*CARDS, &mut vec![]).is_err(),
            "{invalid:?}"
        );
        assert_eq!(format!("{branch:?}"), format!("{state:?}"));
    }
}

#[test]
fn grouped_cargo_cannot_bypass_an_immediately_required_attack() {
    use sorcery_engine::effects::conjure_artifact_for;
    for pickup in [false, true] {
        let mut state = realm(0);
        let carrier = minion(&mut state, "Bosk Troll", 0, 6);
        let bearer = (!pickup).then_some(carrier);
        conjure_artifact_for(&mut state, "Bull Whip", 0, 6, Region::Surface, bearer);
        let whip = state.artifacts[0].id;
        assert!(!state.grouped_actions(Player::P0).cargo.is_empty());
        let mut unbound = state.clone();
        unbound
            .apply_cargo(Player::P0, carrier, pickup, &[whip], &[])
            .unwrap();
        assert_eq!(unbound.artifacts[0].carried_by, pickup.then_some(carrier));
        minion(&mut state, "The Green Knight", 1, 7);
        assert_eq!(choices(&state, 0), [move_to(carrier, 7)]);
        assert!(state.grouped_actions(Player::P0).cargo.is_empty());
        assert!(state.apply_cargo(Player::P0, carrier, pickup, &[whip], &[]).is_err());
        assert_eq!(state.artifacts[0].carried_by, bearer);
    }
}

// A full packed path is only a prefix when another step is actually
// possible. Stopping on a non-required square cannot evade a forced attack.
#[test]
fn cancelling_a_long_mandatory_route_spends_nothing_and_a_dead_end_is_rejected() {
    use sorcery_engine::session::MovePath;
    let outward = [1, 2, 3, 4, 9, 8, 7, 6, 11, 12, 13, 14, 19];
    let steps = outward
        .into_iter()
        .chain(outward.into_iter().rev().skip(1))
        .chain([0, 5])
        .map(surface)
        .collect::<Vec<_>>();
    assert_eq!(steps.len(), MovePath::CAPACITY);
    let path = MovePath::from_steps(&steps).unwrap();
    for extendible in [true, false] {
        let mut state = realm(0);
        for sq in 0..20 {
            let site = if sq == 5 && !extendible {
                "Valley"
            } else {
                "Pond"
            };
            state.sites[sq] = Some(Site::played(card(site), 0, sq as u8));
        }
        let actor = minion(&mut state, "Sir Pelleas", 0, 0);
        let knight = minion(&mut state, "The Green Knight", 1, 6);
        let required = choices(&state, 0);
        assert!(!required.is_empty());
        assert!(required.iter().all(|reply| match reply {
            Action::MoveUnit { unit_id, dest } => *unit_id == actor && *dest == surface(6),
            Action::MoveByPath { unit_id, path, .. } =>
                *unit_id == actor && path.destination() == Some(surface(6)),
            _ => false,
        }));
        let start = Action::MoveByPath {
            unit_id: actor,
            path,
            attack: None,
        };
        let declare =
            |s: &mut GameState| apply_action_with::<false, _>(s, 0, start, &*CARDS, &mut vec![]);
        assert_eq!(declare(&mut state).is_ok(), extendible);
        if extendible {
            assert!(!choices(&state, 0).contains(&Action::FinishSelection));
            act(&mut state, 0, Action::ChooseStep { dest: None });
        }
        assert_eq!(get(&state, actor).sq, 0);
        assert!(!get(&state, actor).tapped);
        assert_eq!(choices(&state, 0), required);
        if extendible {
            declare(&mut state).unwrap();
            act(
                &mut state,
                0,
                Action::ChooseStep {
                    dest: Some(surface(6)),
                },
            );
            act(&mut state, 0, Action::FinishSelection);
            assert_eq!(
                choices(&state, 0),
                [finish_move(actor, Some(AttackTarget::Unit(knight)))]
            );
        }
    }
}

// A direct move-and-attack is shorthand for the published move followed by
// the attack choice. It is legal exactly when both halves are legal.
#[test]
fn mandatory_attacks_accept_shortcuts_for_only_the_required_targets() {
    use sorcery_engine::session::MovePath;
    for path in [false, true] {
        for berserker in [false, true] {
            let mut state = realm(0);
            let required = if berserker {
                "Foot Soldier"
            } else {
                "The Green Knight"
            };
            let mover = if berserker {
                "Tvinnax Berserker"
            } else {
                "Bosk Troll"
            };
            let attacker_id = minion(&mut state, mover, 0, 6);
            let victim = minion(&mut state, required, 1, 7);
            let spare = minion(&mut state, "Foot Soldier", 1, 7);
            get_mut(&mut state, spare).tapped = true;
            state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
            assert_eq!(choices(&state, 0), [move_to(attacker_id, 7)]);
            for (target, permitted) in [
                (AttackTarget::Unit(victim), true),
                (AttackTarget::Unit(spare), berserker),
                (AttackTarget::Site, false),
            ] {
                let mut shortcut = state.clone();
                let dest = surface(7);
                let action = if path {
                    Action::MoveByPath {
                        unit_id: attacker_id,
                        path: MovePath::from_steps(&[dest]).unwrap(),
                        attack: Some(target),
                    }
                } else {
                    Action::MoveAndAttack {
                        attacker_id,
                        dest,
                        target,
                    }
                };
                let result =
                    apply_action_with::<false, _>(&mut shortcut, 0, action, &*CARDS, &mut vec![]);
                assert_eq!(result.is_ok(), permitted, "{action:?} returned {result:?}");
                let mut expected = state.clone();
                if permitted {
                    act(&mut expected, 0, move_to(attacker_id, 7));
                    act(&mut expected, 0, finish_move(attacker_id, Some(target)));
                    // The explicit route necessarily issues one more decision ID.
                    assert_eq!(
                        format!("{:?}", shortcut.units),
                        format!("{:?}", expected.units)
                    );
                    assert_eq!(
                        format!("{:?}", shortcut.players),
                        format!("{:?}", expected.players)
                    );
                    assert_eq!(shortcut.action_player(), expected.action_player());
                    let chooser = expected.action_player();
                    assert_eq!(choices(&shortcut, chooser), choices(&expected, chooser));
                } else {
                    assert_eq!(format!("{shortcut:?}"), format!("{state:?}"));
                }
            }
        }
    }
}

// Codex §18.14 and §76.8. Model an arrival trigger granting Stealth to
// both occupants to separate an actual guard from the original target.
#[test]
fn only_the_defending_unit_bypasses_the_final_attack_target_check() {
    use sorcery_engine::effects::{ScriptRegistry, SiteMovementHook};
    fn hide_occupants(s: &mut GameState, site: Site, _: u16, from: Option<Loc>, to: Loc, _: bool) {
        if from.is_some() && site.sq == to.sq {
            for unit in &mut s.units {
                if unit.controller == 1 && unit.sq == site.sq {
                    unit.stealth = true;
                }
            }
        }
    }
    struct Entry;
    impl ScriptRegistry for Entry {
        fn site_movement(&self, _: CardId) -> Option<SiteMovementHook> {
            Some(hide_occupants)
        }
    }
    for city in [false, true] {
        let mut state = realm(0);
        let target_id = minion(&mut state, "Foot Soldier", 1, 7);
        let guard = minion(&mut state, "Amazon Warriors", 1, 8);
        let attack = if city {
            state.sites[7] = Some(Site::played(card("Free City"), 0, 7));
            Action::SiteAttack {
                at: surface(7),
                target_id,
            }
        } else {
            let attacker_id = minion(&mut state, "Bosk Troll", 0, 7);
            Action::AttackUnit {
                attacker_id,
                target_id,
            }
        };
        act(&mut state, 0, attack);
        let response = defend(&state, guard);
        apply_action_with::<false, _>(&mut state, 1, response, &Entry, &mut vec![]).unwrap();
        assert!(get(&state, target_id).stealth);
        let stay = Action::StayInFight { stay: true };
        if choices(&state, 1).contains(&stay) {
            act(&mut state, 1, stay);
        }
        assert!(
            !state.has_pending_response(),
            "site attack {city} offered {:?}",
            choices(&state, 0)
        );
        assert_eq!(get(&state, target_id).damage, 0);
        assert!(get(&state, target_id).stealth);
        assert_eq!(get(&state, guard).damage, 3);
        assert!(get(&state, guard).tapped);
    }
}

// A declaration cannot preselect a different target to bypass an obligation
// which became active during the move.
#[test]
fn a_new_mandatory_target_is_checked_again_after_arrival() {
    use sorcery_engine::effects::{ScriptRegistry, SiteMovementHook};
    fn arrive(s: &mut GameState, site: Site, _: u16, from: Option<Loc>, to: Loc, _: bool) {
        if from.is_some() && site.sq == to.sq {
            summon_token_at(s, "The Green Knight", 1, to.sq, to.region).unwrap();
        }
    }
    struct Entry;
    impl ScriptRegistry for Entry {
        fn site_movement(&self, _: CardId) -> Option<SiteMovementHook> {
            Some(arrive)
        }
    }
    for shortcut in [false, true] {
        let mut state = realm(0);
        let attacker_id = minion(&mut state, "Bosk Troll", 0, 6);
        let spare = minion(&mut state, "Foot Soldier", 1, 7);
        let action = if shortcut {
            Action::MoveAndAttack {
                attacker_id,
                dest: surface(7),
                target: AttackTarget::Unit(spare),
            }
        } else {
            move_to(attacker_id, 7)
        };
        apply_action_with::<false, _>(&mut state, 0, action, &Entry, &mut vec![]).unwrap();
        let knight = state
            .units
            .iter()
            .find(|u| u.card == card("The Green Knight"))
            .unwrap()
            .id;
        assert_eq!(state.action_player(), 0);
        assert_eq!(
            choices(&state, 0),
            [finish_move(attacker_id, Some(AttackTarget::Unit(knight)))]
        );
        assert_eq!(get(&state, spare).damage, 0);
    }
}

// §§76.5, 81.1. The unit has paid to defend and reached the attack.
// Losing its abilities at the destination stops its strike, not its arrival.
#[test]
fn a_defender_disabled_on_arrival_still_joins_the_fight() {
    for (active, sq) in [(0, 12), (1, 7)] {
        let enemy = 1 - active;
        for spider in [false, true] {
            let mut state = realm(active);
            let attacker_id = state.players[active as usize].avatar_unit_id;
            get_mut(&mut state, attacker_id).sq = sq;
            if spider {
                summon_token_at(&mut state, "Root Spider", active, sq, Region::Underground)
                    .unwrap();
            }
            let guard = minion(&mut state, "Bosk Troll", enemy, sq - 1);
            settle(&mut state);
            assert!(!get(&state, guard).is_disabled());
            act(&mut state, active, Action::AttackSite { attacker_id, sq });
            let join = defend(&state, guard);
            act(&mut state, enemy, join);
            assert!(!state.has_pending_response());
            assert_eq!(get(&state, guard).sq, sq);
            assert!(get(&state, guard).tapped);
            assert_eq!(get(&state, guard).is_disabled(), spider);
            assert_eq!(
                state.avatar_of(enemy).unwrap().life,
                20,
                "disabled {spider}"
            );
            assert_eq!(get(&state, guard).damage, 1);
            assert_eq!(get(&state, attacker_id).life, if spider { 20 } else { 17 });
        }
    }
}
